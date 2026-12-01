//! Spike: Eclipse Zenoh as the Loop transport.
//!
//! Questions this spike answers:
//! 1. Can two nodes form an encrypted, mutually authenticated carrier (mTLS, Loop CA)?
//! 2. Is an identity from another CA rejected at the transport level?
//! 3. Can a node expose resources (read), actions (write) and an event stream?
//! 4. Does membership grant access? (it must not: per-identity ACL, default deny)
//! 5. What happens with multi-hop routing (authorization is per link, not end-to-end)?

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use clap::{Parser, Subcommand};
use serde_json::json;
use zenoh::{Config, Session};

const LOOP: &str = "loop/personal";

#[derive(Parser)]
#[command(name = "loop-spike")]
struct Cli {
    /// Identity to use: certs/<identity>.pem + certs/<identity>.key
    #[arg(long, short, global = true, default_value = "cli")]
    identity: String,
    /// Directory with the key material (see gen-certs.sh)
    #[arg(long, global = true, default_value = "certs")]
    certs: PathBuf,
    /// CA that defines the Loop membership (defaults to <certs>/ca.pem)
    #[arg(long, global = true)]
    ca: Option<PathBuf>,
    /// Endpoint(s) to connect to, e.g. tls/127.0.0.1:7447
    #[arg(long, short, global = true)]
    connect: Vec<String>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run a Loop node exposing resources under loop/personal/devices/<identity>/
    Node {
        /// Endpoint to listen on
        #[arg(long, short, default_value = "tls/0.0.0.0:7447")]
        listen: String,
        /// ACL policy file applied to this node's links
        #[arg(long, default_value = "acl.json5")]
        acl: PathBuf,
    },
    /// Read a resource (relative to loop/personal/, e.g. devices/office/uptime)
    Get { resource: String },
    /// Write to a resource (e.g. devices/notebook/notify "hello")
    Put { resource: String, value: String },
    /// Follow the distributed event stream
    Tail,
}

fn z<T>(r: zenoh::Result<T>) -> Result<T> {
    r.map_err(|e| anyhow!("{e}"))
}

fn abs(p: &Path) -> Result<String> {
    let p = std::fs::canonicalize(p).with_context(|| format!("missing {}", p.display()))?;
    Ok(p.to_string_lossy().into_owned())
}

fn config(cli: &Cli, mode: &str, listen: Option<&str>, acl: Option<&Path>) -> Result<Config> {
    let ca = cli.ca.clone().unwrap_or_else(|| cli.certs.join("ca.pem"));
    let cert = abs(&cli.certs.join(format!("{}.pem", cli.identity)))?;
    let key = abs(&cli.certs.join(format!("{}.key", cli.identity)))?;
    let ca = abs(&ca)?;

    let conf = json!({
        "mode": mode,
        "connect": { "endpoints": cli.connect },
        "listen": { "endpoints": listen.map(|l| vec![l]).unwrap_or_default() },
        // Explicit endpoints only: discovery is a separate question (mDNS) for later.
        "scouting": { "multicast": { "enabled": false }, "gossip": { "enabled": mode == "peer" } },
        "transport": { "link": {
            // Only TLS links are accepted by the node (listen endpoint is tls/...).
            "tls": {
                "root_ca_certificate": ca,
                "enable_mtls": true,
                "listen_certificate": cert, "listen_private_key": key,
                "connect_certificate": cert, "connect_private_key": key,
                // Identity belongs to the node, not to its network address.
                "verify_name_on_connect": false,
                "close_link_on_expiration": true,
            }
        }},
    });
    let mut config = z(Config::from_json5(&conf.to_string()))?;
    if let Some(acl) = acl {
        let policy = std::fs::read_to_string(acl).with_context(|| format!("reading {}", acl.display()))?;
        z(config.insert_json5("access_control", &policy))?;
    }
    Ok(config)
}

async fn open(cli: &Cli, mode: &str, listen: Option<&str>, acl: Option<&Path>) -> Result<Session> {
    let session = z(zenoh::open(config(cli, mode, listen, acl)?).await)?;
    Ok(session)
}

fn hostname() -> String {
    std::fs::read_to_string("/etc/hostname")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "unknown".into())
}

fn uptime() -> String {
    std::fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next().map(str::to_string))
        .unwrap_or_else(|| "unknown".into())
}

async fn run_node(cli: &Cli, listen: &str, acl: &Path) -> Result<()> {
    let name = cli.identity.clone();
    let session = open(cli, "peer", Some(listen), Some(acl)).await?;
    let base = format!("{LOOP}/devices/{name}");
    let events = format!("{LOOP}/events/{name}");
    eprintln!("[{name}] node up, zid={} listening on {listen}", session.zid());

    // Readable resources: answered on demand via queryables.
    let queryable = z(session.declare_queryable(format!("{base}/*")).await)?;
    // Action resource: a write triggers something on this device.
    let notify = z(session.declare_subscriber(format!("{base}/notify")).await)?;

    let s = session.clone();
    let ev = events.clone();
    let n = name.clone();
    tokio::spawn(async move {
        while let Ok(sample) = notify.recv_async().await {
            let msg = sample.payload().try_to_string().unwrap_or_default().to_string();
            println!("[{n}] NOTIFY: {msg}");
            let _ = s.put(&ev, format!("notified: {msg}")).await;
        }
    });

    let s = session.clone();
    let n = name.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(10));
        loop {
            tick.tick().await;
            if let Err(e) = s.put(&events, format!("heartbeat uptime={}", uptime())).await {
                eprintln!("[{n}] event publish failed: {e}");
            }
        }
    });

    loop {
        tokio::select! {
            q = queryable.recv_async() => {
                let Ok(query) = q else { break };
                let res = query.key_expr().as_str().rsplit('/').next().unwrap_or("");
                let value = match res {
                    "hostname" => hostname(),
                    "uptime" => uptime(),
                    "identity" => name.clone(),
                    _ => continue, // unknown resource: no reply
                };
                eprintln!("[{name}] served {}", query.key_expr());
                // Reply on the concrete key, so wildcard queries get one answer per device.
                if let Err(e) = query.reply(format!("{base}/{res}"), value).await {
                    eprintln!("[{name}] reply failed: {e}");
                }
            }
            _ = tokio::signal::ctrl_c() => break,
        }
    }
    z(session.close().await)?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match &cli.cmd {
        Cmd::Node { listen, acl } => run_node(&cli, listen, acl).await,
        Cmd::Get { resource } => {
            if cli.connect.is_empty() {
                bail!("--connect is required");
            }
            let session = open(&cli, "client", None, None).await?;
            let replies = z(session
                .get(format!("{LOOP}/{resource}"))
                .timeout(Duration::from_secs(3))
                .await)?;
            let mut got = false;
            while let Ok(reply) = replies.recv_async().await {
                match reply.result() {
                    Ok(s) => {
                        got = true;
                        println!("{} = {}", s.key_expr(), s.payload().try_to_string().unwrap_or_default());
                    }
                    Err(e) => eprintln!("error: {}", e.payload().try_to_string().unwrap_or_default()),
                }
            }
            z(session.close().await)?;
            if !got {
                bail!("no reply (resource missing, node unreachable, or access denied)");
            }
            Ok(())
        }
        Cmd::Put { resource, value } => {
            let session = open(&cli, "client", None, None).await?;
            z(session.put(format!("{LOOP}/{resource}"), value.as_str()).await)?;
            // give the message time to leave before closing
            tokio::time::sleep(Duration::from_millis(300)).await;
            z(session.close().await)?;
            Ok(())
        }
        Cmd::Tail => {
            let session = open(&cli, "client", None, None).await?;
            let sub = z(session.declare_subscriber(format!("{LOOP}/events/**")).await)?;
            loop {
                tokio::select! {
                    s = sub.recv_async() => {
                        let Ok(s) = s else { break };
                        println!("{} {}", s.key_expr(), s.payload().try_to_string().unwrap_or_default());
                    }
                    _ = tokio::signal::ctrl_c() => break,
                }
            }
            z(session.close().await)?;
            Ok(())
        }
    }
}

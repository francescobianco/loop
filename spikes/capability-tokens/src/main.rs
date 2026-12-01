//! Spike: end-to-end capability tokens for the Loop carrier.
//!
//! The first spike showed that Zenoh ACLs authorize per *link*: a relay node is trusted for
//! everything that flows through it. Here the decision moves to the *resource owner*:
//!
//! * the Loop root key (the CA key) issues biscuit tokens: `right(<key expr>, <op>)`,
//!   bound to a holder key and an expiry;
//! * holders can attenuate their token offline (narrower resources, shorter life);
//! * every request is an envelope signed by the holder (proof of possession):
//!   op + key + payload hash + timestamp + nonce + token hash;
//! * the owner node verifies signature, freshness, nonce, token, revocation and policy,
//!   and answers with an explicit error when it denies.
//!
//! Relays forward envelopes but cannot forge, alter, replay or widen them.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Context, Result};
use biscuit_auth::builder::{date, string, AuthorizerBuilder, BiscuitBuilder, BlockBuilder, Term};
use biscuit_auth::{Algorithm, Biscuit, KeyPair, PublicKey};
use clap::{Parser, Subcommand};
use ed25519_dalek::pkcs8::DecodePrivateKey;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use zenoh::key_expr::KeyExpr;
use zenoh::{Config, Session};

const LOOP: &str = "loop/personal";
const REVOCATIONS: &str = "loop/personal/sys/revocations";
const FRESHNESS_MS: u64 = 30_000;

// ---------------------------------------------------------------------------------------------
// CLI

#[derive(Parser)]
#[command(name = "loop-cap")]
struct Cli {
    /// Identity: certs/<identity>.{pem,key} for mTLS and request signatures
    #[arg(long, short, global = true, default_value = "cli")]
    identity: String,
    #[arg(long, global = true, default_value = "certs")]
    certs: PathBuf,
    /// Endpoint(s) to connect to, e.g. tls/127.0.0.1:7447
    #[arg(long, short, global = true)]
    connect: Vec<String>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run a node owning resources under loop/personal/devices/<identity>/
    Node {
        #[arg(long, short, default_value = "tls/0.0.0.0:7447")]
        listen: String,
    },
    /// Issue a token with the Loop root key (certs/ca.key)
    Issue {
        /// Holder identity (its public key certs/<to>.pub is bound into the token)
        #[arg(long)]
        to: String,
        /// Right as OP:KEYEXPR, e.g. read:loop/personal/devices/**  (repeatable)
        #[arg(long = "right", required = true)]
        rights: Vec<String>,
        /// Lifetime in seconds
        #[arg(long, default_value_t = 86_400)]
        ttl: u64,
        #[arg(long, short)]
        out: PathBuf,
    },
    /// Attenuate a token offline (no root key needed)
    Attenuate {
        #[arg(long)]
        token: PathBuf,
        /// Allow only OP:KEY (exact resource, repeatable)
        #[arg(long = "only")]
        only: Vec<String>,
        /// New, shorter lifetime in seconds
        #[arg(long)]
        ttl: Option<u64>,
        #[arg(long, short)]
        out: PathBuf,
    },
    /// Print a token's blocks
    Inspect { token: PathBuf },
    /// Read a resource (key relative to loop/personal/)
    Get {
        #[arg(long)]
        token: PathBuf,
        resource: String,
        /// Save the signed envelope (to simulate a relay capturing it)
        #[arg(long)]
        dump: Option<PathBuf>,
        /// Only write the envelope, do not send it
        #[arg(long)]
        no_send: bool,
    },
    /// Invoke a write/action resource
    Put {
        #[arg(long)]
        token: PathBuf,
        resource: String,
        value: String,
        #[arg(long)]
        dump: Option<PathBuf>,
    },
    /// Attacker tooling: resend a captured envelope, optionally tampered
    Replay {
        envelope: PathBuf,
        /// Change the payload without re-signing
        #[arg(long)]
        set_payload: Option<String>,
        /// Change the target key without re-signing
        #[arg(long)]
        set_key: Option<String>,
        /// Keep the stolen token but re-sign the envelope with *my* identity key
        #[arg(long)]
        resign: bool,
    },
    /// Revoke a token (and everything attenuated from it), signed by the root key
    Revoke {
        #[arg(long)]
        token: PathBuf,
    },
}

// ---------------------------------------------------------------------------------------------
// Keys and helpers

fn z<T>(r: zenoh::Result<T>) -> Result<T> {
    r.map_err(|e| anyhow!("{e}"))
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64
}

fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

fn read_trim(p: &Path) -> Result<String> {
    Ok(std::fs::read_to_string(p).with_context(|| format!("reading {}", p.display()))?.trim().to_string())
}

fn signing_key(certs: &Path, name: &str) -> Result<SigningKey> {
    let p = certs.join(format!("{name}.key"));
    SigningKey::from_pkcs8_pem(&read_trim(&p)?).map_err(|e| anyhow!("{}: {e}", p.display()))
}

fn verifying_key(hex_str: &str) -> Result<VerifyingKey> {
    let bytes: [u8; 32] = hex::decode(hex_str)?.try_into().map_err(|_| anyhow!("bad key length"))?;
    Ok(VerifyingKey::from_bytes(&bytes)?)
}

fn root_public(certs: &Path) -> Result<PublicKey> {
    let hex_str = read_trim(&certs.join("root.pub"))?;
    PublicKey::from_bytes_hex(&hex_str, Algorithm::Ed25519).map_err(|e| anyhow!("{e}"))
}

fn load_token(certs: &Path, p: &Path) -> Result<Biscuit> {
    let b64 = read_trim(p)?;
    Biscuit::from_base64(&b64, root_public(certs)?).map_err(|e| anyhow!("invalid token: {e}"))
}

fn parse_right(s: &str) -> Result<(String, String)> {
    let (op, key) = s.split_once(':').ok_or_else(|| anyhow!("expected OP:KEY, got {s}"))?;
    if !matches!(op, "read" | "write") {
        bail!("unknown operation {op} (read|write)");
    }
    KeyExpr::try_from(key.to_string()).map_err(|e| anyhow!("bad key expression {key}: {e}"))?;
    Ok((op.to_string(), key.to_string()))
}

fn expiry(ttl: u64) -> Term {
    date(&(SystemTime::now() + Duration::from_secs(ttl)))
}

// ---------------------------------------------------------------------------------------------
// Signed request envelope

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Envelope {
    op: String,
    key: String,
    payload: String,
    ts: u64,
    nonce: String,
    holder: String,
    token: String,
    sig: String,
}

impl Envelope {
    fn signed_bytes(&self) -> Vec<u8> {
        format!(
            "loop-req-v1\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
            self.op,
            self.key,
            sha256_hex(self.payload.as_bytes()),
            self.ts,
            self.nonce,
            self.holder,
            sha256_hex(self.token.as_bytes())
        )
        .into_bytes()
    }

    fn new(sk: &SigningKey, token: String, op: &str, key: String, payload: String) -> Self {
        let mut e = Envelope {
            op: op.into(),
            key,
            payload,
            ts: now_ms(),
            nonce: hex::encode(rand::random::<[u8; 16]>()),
            holder: hex::encode(sk.verifying_key().as_bytes()),
            token,
            sig: String::new(),
        };
        e.sign(sk);
        e
    }

    fn sign(&mut self, sk: &SigningKey) {
        self.sig = hex::encode(sk.sign(&self.signed_bytes()).to_bytes());
    }
}

// ---------------------------------------------------------------------------------------------
// Owner-side verification

struct Guard {
    root: PublicKey,
    root_vk: VerifyingKey,
    revoked: Mutex<HashSet<Vec<u8>>>,
    nonces: Mutex<HashMap<String, u64>>,
}

impl Guard {
    /// Checks that do not depend on the concrete resource. Runs once per request.
    fn verify_envelope(&self, env: &Envelope, wire_key: &str) -> Result<Biscuit, String> {
        if env.key != wire_key {
            return Err(format!("envelope key {} does not match routed key {wire_key}", env.key));
        }
        let vk = verifying_key(&env.holder).map_err(|e| format!("bad holder key: {e}"))?;
        let sig = hex::decode(&env.sig)
            .ok()
            .and_then(|b| Signature::from_slice(&b).ok())
            .ok_or("malformed signature")?;
        vk.verify(&env.signed_bytes(), &sig).map_err(|_| "bad signature (envelope altered or not signed by holder)")?;

        let now = now_ms();
        if now.abs_diff(env.ts) > FRESHNESS_MS {
            return Err("stale request (timestamp outside freshness window)".into());
        }
        {
            let mut nonces = self.nonces.lock().unwrap();
            nonces.retain(|_, ts| now.saturating_sub(*ts) < 2 * FRESHNESS_MS);
            if nonces.insert(env.nonce.clone(), env.ts).is_some() {
                return Err("replayed request (nonce already seen)".into());
            }
        }

        let token = Biscuit::from_base64(&env.token, self.root).map_err(|e| format!("invalid token: {e}"))?;
        let revoked = self.revoked.lock().unwrap();
        if token.revocation_identifiers().iter().any(|id| revoked.contains(id)) {
            return Err("token revoked".into());
        }
        Ok(token)
    }

    /// Policy decision for one concrete resource.
    fn authorize(&self, token: &Biscuit, env: &Envelope, resource: &str) -> Result<(), String> {
        let concrete = KeyExpr::try_from(resource.to_string()).map_err(|e| e.to_string())?;
        let requested = KeyExpr::try_from(env.key.clone()).map_err(|e| e.to_string())?;
        if !requested.includes(&concrete) {
            return Err("resource not covered by request".into());
        }

        // 1. Rights are facts of the authority block (signed by the root key).
        let mut probe = AuthorizerBuilder::new().build(token).map_err(|e| e.to_string())?;
        let rights: Vec<(String, String)> =
            probe.query("data($k, $op) <- right($k, $op)").map_err(|e| e.to_string())?;
        // Key-expression matching is done here (Zenoh semantics), not in Datalog.
        let granted = rights.iter().any(|(k, op)| {
            op == &env.op && KeyExpr::try_from(k.clone()).map(|k| k.includes(&concrete)).unwrap_or(false)
        });

        // 2. The request context; every check of every block (holder binding, expiry,
        //    attenuations) must pass, and a policy must allow.
        let mut params = HashMap::new();
        params.insert("r".to_string(), string(resource));
        params.insert("op".to_string(), string(&env.op));
        params.insert("pk".to_string(), string(&env.holder));
        let mut code = String::from("resource({r}); operation({op}); proof_key({pk});\n");
        if granted {
            code.push_str("granted({op});\n");
        }
        code.push_str("allow if granted($op), operation($op);\n");
        let mut authorizer = AuthorizerBuilder::new()
            .time()
            .code_with_params(code, params, HashMap::new())
            .map_err(|e| e.to_string())?
            .build(token)
            .map_err(|e| e.to_string())?;
        authorizer.authorize().map(|_| ()).map_err(|e| describe(&e))
    }

    fn apply_revocation(&self, msg: &[u8]) -> Result<usize> {
        let r: Revocation = serde_json::from_slice(msg)?;
        let sig = Signature::from_slice(&hex::decode(&r.sig)?)?;
        self.root_vk.verify(&r.signed_bytes(), &sig).map_err(|_| anyhow!("revocation not signed by root"))?;
        let mut revoked = self.revoked.lock().unwrap();
        for id in &r.ids {
            revoked.insert(hex::decode(id)?);
        }
        Ok(r.ids.len())
    }
}

fn describe(e: &biscuit_auth::error::Token) -> String {
    use biscuit_auth::error::{FailedCheck, Logic, Token};
    match e {
        Token::FailedLogic(Logic::Unauthorized { checks, .. }) if !checks.is_empty() => {
            let failed: Vec<String> = checks
                .iter()
                .map(|c| match c {
                    FailedCheck::Block(b) => format!("block {}: {}", b.block_id, b.rule),
                    FailedCheck::Authorizer(a) => format!("authorizer: {}", a.rule),
                })
                .collect();
            format!("denied, failed checks: {}", failed.join("; "))
        }
        Token::FailedLogic(Logic::NoMatchingPolicy { .. })
        | Token::FailedLogic(Logic::Unauthorized { .. }) => "denied: token grants no such right".into(),
        other => format!("denied: {other}"),
    }
}

#[derive(Serialize, Deserialize)]
struct Revocation {
    ids: Vec<String>,
    ts: u64,
    sig: String,
}

impl Revocation {
    fn signed_bytes(&self) -> Vec<u8> {
        format!("loop-revoke-v1\n{}\n{}", self.ids.join(","), self.ts).into_bytes()
    }
}

// ---------------------------------------------------------------------------------------------
// Transport (same mTLS perimeter as the first spike, no Zenoh ACL)

fn abs(p: &Path) -> Result<String> {
    let p = std::fs::canonicalize(p).with_context(|| format!("missing {}", p.display()))?;
    Ok(p.to_string_lossy().into_owned())
}

async fn open(cli: &Cli, mode: &str, listen: Option<&str>) -> Result<Session> {
    let cert = abs(&cli.certs.join(format!("{}.pem", cli.identity)))?;
    let key = abs(&cli.certs.join(format!("{}.key", cli.identity)))?;
    let ca = abs(&cli.certs.join("ca.pem"))?;
    let conf = json!({
        "mode": mode,
        "connect": { "endpoints": cli.connect },
        "listen": { "endpoints": listen.map(|l| vec![l]).unwrap_or_default() },
        "scouting": { "multicast": { "enabled": false }, "gossip": { "enabled": mode == "peer" } },
        "transport": { "link": { "tls": {
            "root_ca_certificate": ca, "enable_mtls": true,
            "listen_certificate": cert, "listen_private_key": key,
            "connect_certificate": cert, "connect_private_key": key,
            "verify_name_on_connect": false,
        }}},
    });
    z(zenoh::open(z(Config::from_json5(&conf.to_string()))?).await)
}

// ---------------------------------------------------------------------------------------------
// Node

fn read_resource(name: &str, res: &str) -> Option<String> {
    match res {
        "hostname" => std::fs::read_to_string("/etc/hostname").ok().map(|s| s.trim().into()),
        "uptime" => std::fs::read_to_string("/proc/uptime")
            .ok()
            .and_then(|s| s.split_whitespace().next().map(str::to_string)),
        "identity" => Some(name.into()),
        _ => None,
    }
}

async fn run_node(cli: &Cli, listen: &str) -> Result<()> {
    let name = cli.identity.clone();
    let root_hex = read_trim(&cli.certs.join("root.pub"))?;
    let guard = Arc::new(Guard {
        root: root_public(&cli.certs)?,
        root_vk: verifying_key(&root_hex)?,
        revoked: Mutex::new(HashSet::new()),
        nonces: Mutex::new(HashMap::new()),
    });
    let session = open(cli, "peer", Some(listen)).await?;
    let base = format!("{LOOP}/devices/{name}");
    eprintln!("[{name}] node up, zid={} on {listen}", session.zid());

    let revocations = z(session.declare_subscriber(REVOCATIONS).await)?;
    let (g, n) = (guard.clone(), name.clone());
    tokio::spawn(async move {
        while let Ok(s) = revocations.recv_async().await {
            match g.apply_revocation(&s.payload().to_bytes()) {
                Ok(k) => eprintln!("[{n}] revocation applied ({k} ids)"),
                Err(e) => eprintln!("[{n}] revocation REJECTED: {e}"),
            }
        }
    });

    let queryable = z(session.declare_queryable(format!("{base}/*")).await)?;
    loop {
        let query = tokio::select! {
            q = queryable.recv_async() => match q { Ok(q) => q, Err(_) => break },
            _ = tokio::signal::ctrl_c() => break,
        };
        let wire_key = query.key_expr().as_str().to_string();
        let env: Envelope = match query.payload().and_then(|p| serde_json::from_slice(&p.to_bytes()).ok()) {
            Some(e) => e,
            None => {
                let _ = query.reply_err("denied: missing or malformed envelope").await;
                eprintln!("[{name}] DENY {wire_key}: no envelope");
                continue;
            }
        };
        let token = match guard.verify_envelope(&env, &wire_key) {
            Ok(t) => t,
            Err(reason) => {
                eprintln!("[{name}] DENY {wire_key}: {reason}");
                let _ = query.reply_err(format!("{name}: {reason}")).await;
                continue;
            }
        };
        for res in ["hostname", "uptime", "identity", "notify"] {
            let resource = format!("{base}/{res}");
            let concrete = KeyExpr::try_from(resource.clone()).unwrap();
            if !KeyExpr::try_from(wire_key.clone()).map(|k| k.includes(&concrete)).unwrap_or(false) {
                continue;
            }
            let outcome = guard.authorize(&token, &env, &resource).and_then(|_| match (env.op.as_str(), res) {
                ("write", "notify") => {
                    println!("[{name}] NOTIFY: {}", env.payload);
                    Ok("ok".to_string())
                }
                ("read", r) => read_resource(&name, r).ok_or_else(|| "not readable".to_string()),
                _ => Err("operation not supported by resource".into()),
            });
            match outcome {
                Ok(v) => {
                    eprintln!("[{name}] ALLOW {} {resource}", env.op);
                    let _ = query.reply(resource, v).await;
                }
                Err(reason) => {
                    eprintln!("[{name}] DENY {} {resource}: {reason}", env.op);
                    let _ = query.reply_err(format!("{resource}: {reason}")).await;
                }
            }
        }
    }
    z(session.close().await)
}

// ---------------------------------------------------------------------------------------------
// Client side

async fn send(cli: &Cli, env: &Envelope) -> Result<()> {
    if cli.connect.is_empty() {
        bail!("--connect is required");
    }
    let session = open(cli, "client", None).await?;
    let replies = z(session
        .get(&env.key)
        .payload(serde_json::to_vec(env)?)
        .timeout(Duration::from_secs(3))
        .await)?;
    let (mut ok, mut errors) = (0, 0);
    while let Ok(reply) = replies.recv_async().await {
        match reply.result() {
            Ok(s) => {
                ok += 1;
                println!("{} = {}", s.key_expr(), s.payload().try_to_string().unwrap_or_default());
            }
            Err(e) => {
                errors += 1;
                println!("ERROR {}", e.payload().try_to_string().unwrap_or_default());
            }
        }
    }
    z(session.close().await)?;
    match (ok, errors) {
        (0, 0) => bail!("no reply: no node owns {} or it is unreachable", env.key),
        (0, _) => bail!("request denied"),
        _ => Ok(()),
    }
}

fn dump(env: &Envelope, path: &Option<PathBuf>) -> Result<()> {
    if let Some(p) = path {
        std::fs::write(p, serde_json::to_string_pretty(env)?)?;
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match &cli.cmd {
        Cmd::Node { listen } => run_node(&cli, listen).await,

        Cmd::Issue { to, rights, ttl, out } => {
            let root = KeyPair::from_private_key_pem(&read_trim(&cli.certs.join("ca.key"))?)
                .map_err(|e| anyhow!("root key: {e}"))?;
            let holder = read_trim(&cli.certs.join(format!("{to}.pub")))?;
            let mut params = HashMap::new();
            params.insert("holder".to_string(), string(&holder));
            params.insert("exp".to_string(), expiry(*ttl));
            let mut code = String::from(
                "check if proof_key({holder});\ncheck if time($t), $t <= {exp};\n",
            );
            for (i, r) in rights.iter().enumerate() {
                let (op, key) = parse_right(r)?;
                params.insert(format!("k{i}"), string(&key));
                params.insert(format!("o{i}"), string(&op));
                code.push_str(&format!("right({{k{i}}}, {{o{i}}});\n"));
            }
            let token = BiscuitBuilder::new()
                .code_with_params(code, params, HashMap::new())
                .map_err(|e| anyhow!("{e}"))?
                .build(&root)
                .map_err(|e| anyhow!("{e}"))?;
            std::fs::write(out, token.to_base64().map_err(|e| anyhow!("{e}"))?)?;
            eprintln!("issued {} ({} bytes)\n{token}", out.display(), token.to_vec().map_err(|e| anyhow!("{e}"))?.len());
            Ok(())
        }

        Cmd::Attenuate { token, only, ttl, out } => {
            let t = load_token(&cli.certs, token)?;
            let mut params = HashMap::new();
            let mut code = String::new();
            if !only.is_empty() {
                let mut alts = vec![];
                for (i, r) in only.iter().enumerate() {
                    let (op, key) = parse_right(r)?;
                    params.insert(format!("k{i}"), string(&key));
                    params.insert(format!("o{i}"), string(&op));
                    alts.push(format!("resource({{k{i}}}), operation({{o{i}}})"));
                }
                code.push_str(&format!("check if {};\n", alts.join(" or ")));
            }
            if let Some(ttl) = ttl {
                params.insert("exp".to_string(), expiry(*ttl));
                code.push_str("check if time($t), $t <= {exp};\n");
            }
            if code.is_empty() {
                bail!("nothing to attenuate: use --only and/or --ttl");
            }
            let block = BlockBuilder::new()
                .code_with_params(code, params, HashMap::new())
                .map_err(|e| anyhow!("{e}"))?;
            let t2 = t.append(block).map_err(|e| anyhow!("{e}"))?;
            std::fs::write(out, t2.to_base64().map_err(|e| anyhow!("{e}"))?)?;
            eprintln!("attenuated {}\n{t2}", out.display());
            Ok(())
        }

        Cmd::Inspect { token } => {
            println!("{}", load_token(&cli.certs, token)?);
            Ok(())
        }

        Cmd::Get { token, resource, dump: d, no_send } => {
            let sk = signing_key(&cli.certs, &cli.identity)?;
            let env = Envelope::new(&sk, read_trim(token)?, "read", format!("{LOOP}/{resource}"), String::new());
            dump(&env, d)?;
            if *no_send {
                return Ok(());
            }
            send(&cli, &env).await
        }

        Cmd::Put { token, resource, value, dump: d } => {
            let sk = signing_key(&cli.certs, &cli.identity)?;
            let env = Envelope::new(&sk, read_trim(token)?, "write", format!("{LOOP}/{resource}"), value.clone());
            dump(&env, d)?;
            send(&cli, &env).await
        }

        Cmd::Replay { envelope, set_payload, set_key, resign } => {
            let mut env: Envelope = serde_json::from_str(&read_trim(envelope)?)?;
            if let Some(p) = set_payload {
                env.payload = p.clone();
            }
            if let Some(k) = set_key {
                env.key = format!("{LOOP}/{k}");
            }
            if *resign {
                let sk = signing_key(&cli.certs, &cli.identity)?;
                env.holder = hex::encode(sk.verifying_key().as_bytes());
                env.ts = now_ms();
                env.nonce = hex::encode(rand::random::<[u8; 16]>());
                env.sign(&sk);
            }
            send(&cli, &env).await
        }

        Cmd::Revoke { token } => {
            let t = load_token(&cli.certs, token)?;
            // The last block id revokes this token and every token derived from it,
            // but not the token it was attenuated from.
            let id = t.revocation_identifiers().last().cloned().ok_or_else(|| anyhow!("empty token"))?;
            let root = signing_key(&cli.certs, "ca")?;
            let mut r = Revocation { ids: vec![hex::encode(id)], ts: now_ms(), sig: String::new() };
            r.sig = hex::encode(root.sign(&r.signed_bytes()).to_bytes());
            let session = open(&cli, "client", None).await?;
            z(session.put(REVOCATIONS, serde_json::to_vec(&r)?).await)?;
            tokio::time::sleep(Duration::from_millis(300)).await;
            z(session.close().await)?;
            eprintln!("revocation published: {}", r.ids[0]);
            Ok(())
        }
    }
}

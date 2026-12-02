//! Presence of a declared resource, seen from this machine.
//!
//! A resource is declared in the loop file. Whether it is reachable from here depends on
//! concrete sources on this machine (today: `~/.hosts`), and whether it is present now
//! depends on actually reaching it.

use std::collections::HashMap;
use std::net::{TcpStream, ToSocketAddrs};
use std::process::Command;
use std::time::Duration;

use crate::declaration::Resource;
use crate::hosts::HostsFile;

const PROBE_TIMEOUT: Duration = Duration::from_millis(1200);

#[derive(Debug, Clone, PartialEq)]
pub enum Presence {
    /// This machine.
    Local,
    /// Reachable now through `via`.
    Present { via: String },
    /// A concrete thread exists, not probed (offline mode).
    Reachable { via: String },
    /// A concrete thread exists, but it does not answer now.
    Absent { via: String },
    /// Declared, but no concrete source on this machine knows how to reach it.
    Declared,
}

/// Where a resource can be reached from here, before probing.
#[derive(Debug, Clone)]
pub enum Thread {
    Local,
    Tcp { host: String, port: u16, source: &'static str },
    None,
}

pub fn local_hostname() -> String {
    std::fs::read_to_string("/etc/hostname")
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

impl Presence {
    /// Higher is better: used to pick the best path of a mobile resource.
    pub fn rank(&self) -> u8 {
        match self {
            Presence::Local | Presence::Present { .. } => 3,
            Presence::Reachable { .. } => 2,
            Presence::Absent { .. } => 1,
            Presence::Declared => 0,
        }
    }
    pub fn is_up(&self) -> bool {
        self.rank() == 3
    }
}

/// How to find out whether a resource is present.
#[derive(Debug, Clone)]
pub enum Plan {
    /// The resource is reached directly from here (a computer).
    Direct(Thread),
    /// The resource is reached through one of several declared nodes (e.g. a wristband).
    Paths(Vec<PathPlan>),
}

#[derive(Debug, Clone)]
pub struct PathPlan {
    pub via: String,
    pub hop: Hop,
}

#[derive(Debug, Clone)]
pub enum Hop {
    /// `via` is this machine and the link is BLE: scan for the advertised name.
    LocalBle { name: String },
    /// `via` is another node: reach it first, the last hop is not verified from here.
    Remote { thread: Thread, link: String },
    /// A link this version cannot check.
    Unsupported { link: String },
}

pub fn plan_for(name: &str, res: &Resource, hosts: &HostsFile, hostname: &str) -> Plan {
    if res.via.is_empty() {
        return Plan::Direct(thread_for(name, hosts, hostname));
    }
    let link = res.link.clone().unwrap_or_else(|| "?".into());
    let paths = res
        .via
        .iter()
        .map(|via| {
            let thread = thread_for(via, hosts, hostname);
            let hop = match (&thread, link.as_str()) {
                (Thread::Local, "ble") => {
                    Hop::LocalBle { name: res.ble_name.clone().unwrap_or_else(|| name.to_string()) }
                }
                (Thread::Local, _) => Hop::Unsupported { link: link.clone() },
                _ => Hop::Remote { thread, link: link.clone() },
            };
            PathPlan { via: via.clone(), hop }
        })
        .collect();
    Plan::Paths(paths)
}

/// Scans BLE advertisements for `secs` seconds with BlueZ.
/// Returns advertised name -> address of the devices seen, or None if Bluetooth is unusable.
pub fn ble_scan(secs: u64) -> Option<HashMap<String, String>> {
    let scan = Command::new("bluetoothctl").args(["--timeout", &secs.to_string(), "scan", "on"]).output().ok()?;
    if !scan.status.success() {
        return None;
    }
    let seen: Vec<String> = String::from_utf8_lossy(&scan.stdout)
        .lines()
        .filter_map(|l| l.split("Device ").nth(1).map(|r| r.chars().take(17).collect::<String>()))
        .collect();
    let known = Command::new("bluetoothctl").arg("devices").output().ok()?;
    let mut found = HashMap::new();
    for line in String::from_utf8_lossy(&known.stdout).lines() {
        // "Device C0:00:A1:B1:02:64 FH-MOS"
        let mut parts = line.splitn(3, ' ');
        if let (Some("Device"), Some(mac), Some(name)) = (parts.next(), parts.next(), parts.next()) {
            if seen.iter().any(|s| s == mac) {
                found.insert(name.trim().to_string(), mac.to_string());
            }
        }
    }
    Some(found)
}

/// Presence of one path, given what was probed.
pub fn path_presence(hop: &Hop, via_presence: Option<&Presence>, ble: Option<&Option<HashMap<String, String>>>) -> Presence {
    match hop {
        Hop::LocalBle { name } => match ble {
            None => Presence::Reachable { via: format!("ble {name}") },
            Some(None) => Presence::Absent { via: "bluetooth non disponibile".into() },
            Some(Some(seen)) => match seen.get(name) {
                Some(mac) => Presence::Present { via: format!("ble {name} {mac}") },
                None => Presence::Absent { via: format!("ble {name} non in vista") },
            },
        },
        Hop::Remote { link, .. } => match via_presence {
            Some(Presence::Present { via }) | Some(Presence::Reachable { via }) => {
                Presence::Reachable { via: format!("{via} → {link} (ultimo salto non verificato)") }
            }
            Some(Presence::Absent { via }) => Presence::Absent { via: via.clone() },
            Some(Presence::Local) => Presence::Reachable { via: link.clone() },
            Some(Presence::Declared) | None => Presence::Declared,
        },
        Hop::Unsupported { link } => Presence::Reachable { via: format!("{link} (non verificabile da questa versione)") },
    }
}

pub fn thread_for(name: &str, hosts: &HostsFile, hostname: &str) -> Thread {
    if !hostname.is_empty() && name.eq_ignore_ascii_case(hostname) {
        return Thread::Local;
    }
    if let Some(rec) = hosts.by_name(name) {
        let host = rec.host().unwrap_or_default();
        if host == "0.0.0.0" || host == "localhost" || host == "127.0.0.1" {
            return Thread::Local;
        }
        let port = rec.get("port").and_then(|p| p.parse().ok()).unwrap_or(22);
        return Thread::Tcp { host: host.to_string(), port, source: "~/.hosts" };
    }
    Thread::None
}

pub fn probe(thread: &Thread) -> Presence {
    match thread {
        Thread::Local => Presence::Local,
        Thread::None => Presence::Declared,
        Thread::Tcp { host, port, source } => {
            let via = format!("{source} → {host}:{port}");
            let reachable = (host.as_str(), *port)
                .to_socket_addrs()
                .ok()
                .into_iter()
                .flatten()
                .any(|addr| TcpStream::connect_timeout(&addr, PROBE_TIMEOUT).is_ok());
            if reachable {
                Presence::Present { via }
            } else {
                Presence::Absent { via }
            }
        }
    }
}

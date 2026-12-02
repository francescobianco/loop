//! Presence of a declared resource, seen from this machine.
//!
//! A resource is declared in the loop file. Whether it is reachable from here depends on
//! concrete sources on this machine (today: `~/.hosts`), and whether it is present now
//! depends on actually reaching it.

use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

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

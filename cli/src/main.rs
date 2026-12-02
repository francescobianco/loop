//! `loop` — command line of the Loop personal distributed ecosystem.

mod declaration;
mod hosts;
mod presence;

use std::io::IsTerminal;
use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};

use hosts::HostsFile;
use std::collections::HashMap;

use presence::{Hop, Plan, Presence, Thread};

const BLE_SCAN_SECS: u64 = 6;

#[derive(Parser)]
#[command(name = "loop", version, about = "Loop — personal distributed ecosystem")]
struct Cli {
    /// Loop repository (myloop). Defaults to $LOOP_REPO, then ~/.config/loop/repo
    #[arg(long, global = true)]
    repo: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Set the local myloop repository used by the other commands
    Init { path: PathBuf },
    /// Show loops and their resources as a tree, with presence seen from this machine
    Ls {
        /// Only these loops
        loops: Vec<String>,
        /// Do not probe the network: show only what is declared and how to reach it
        #[arg(long)]
        offline: bool,
    },
}

fn config_file() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("loop").join("repo"))
}

fn resolve_repo(cli: &Cli) -> Result<PathBuf> {
    if let Some(r) = &cli.repo {
        return Ok(r.clone());
    }
    if let Some(r) = std::env::var_os("LOOP_REPO") {
        return Ok(PathBuf::from(r));
    }
    if let Some(cfg) = config_file() {
        if let Ok(s) = std::fs::read_to_string(&cfg) {
            return Ok(PathBuf::from(s.trim()));
        }
    }
    bail!("no loop repository configured: run `loop init <path-to-myloop>`")
}

struct Style {
    color: bool,
}

impl Style {
    fn paint(&self, code: &str, s: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }
    fn bold(&self, s: &str) -> String {
        self.paint("1", s)
    }
    fn dim(&self, s: &str) -> String {
        self.paint("2", s)
    }
    fn presence(&self, p: &Presence) -> (String, String) {
        let (code, label, via) = match p {
            Presence::Local => ("32", "● locale", String::new()),
            Presence::Present { via } => ("32", "● presente", via.clone()),
            Presence::Reachable { via } => ("33", "◐ raggiungibile", via.clone()),
            Presence::Absent { via } => ("31", "○ assente", via.clone()),
            Presence::Declared => ("90", "· dichiarato", "nessun accesso da qui".into()),
        };
        // pad the raw label so ANSI codes do not break the alignment
        (self.paint(code, &format!("{label:<15}")), via)
    }
}

fn ls(cli: &Cli, only: &[String], offline: bool) -> Result<()> {
    let repo = resolve_repo(cli)?;
    let mut loops = declaration::load_all(&repo)?;
    if !only.is_empty() {
        loops.retain(|(_, l)| only.contains(&l.name));
        if loops.is_empty() {
            bail!("no loop named {} in {}", only.join(", "), repo.display());
        }
    }
    let hosts = HostsFile::load(HostsFile::default_path()).context("reading ~/.hosts")?;
    if let (Some(mode), Some(path)) = (hosts.insecure_mode, &hosts.path) {
        eprintln!(
            "attenzione: {} ha permessi {:o}: contiene segreti, usa `chmod 600 {}`",
            path.display(),
            mode,
            path.display()
        );
    }
    let hostname = presence::local_hostname();

    // Plan how to check each resource, then probe everything in parallel:
    // one TCP connect per thread, and a single shared BLE scan if needed.
    let plans: Vec<Vec<Plan>> = loops
        .iter()
        .map(|(_, l)| l.resources.iter().map(|(n, r)| presence::plan_for(n, r, &hosts, &hostname)).collect())
        .collect();
    let needs_ble = !offline
        && plans.iter().flatten().any(|p| {
            matches!(p, Plan::Paths(ps) if ps.iter().any(|x| matches!(x.hop, Hop::LocalBle { .. })))
        });

    let tcp = |thread: &Thread| match (thread, offline) {
        (Thread::Tcp { host, port, source }, true) => Presence::Reachable { via: format!("{source} → {host}:{port}") },
        _ => presence::probe(thread),
    };

    let (direct, remote, ble) = std::thread::scope(|s| {
        let ble = needs_ble.then(|| s.spawn(|| presence::ble_scan(BLE_SCAN_SECS)));
        // (loop index, resource index, path index or None) -> handle
        let mut handles = vec![];
        for (i, ps) in plans.iter().enumerate() {
            for (j, plan) in ps.iter().enumerate() {
                match plan {
                    Plan::Direct(t) => handles.push(((i, j, None), s.spawn(move || tcp(t)))),
                    Plan::Paths(paths) => {
                        for (k, path) in paths.iter().enumerate() {
                            if let Hop::Remote { thread, .. } = &path.hop {
                                handles.push(((i, j, Some(k)), s.spawn(move || tcp(thread))));
                            }
                        }
                    }
                }
            }
        }
        let mut direct = HashMap::new();
        let mut remote = HashMap::new();
        for (key, h) in handles {
            let p = h.join().unwrap_or(Presence::Declared);
            match key {
                (i, j, None) => direct.insert((i, j), p),
                (i, j, Some(k)) => remote.insert((i, j, k), p),
            };
        }
        (direct, remote, ble.map(|h| h.join().ok().flatten()))
    });

    // Assemble: one presence per resource, plus the paths of mobile resources.
    let results: Vec<Vec<(Presence, Vec<(String, Presence)>)>> = plans
        .iter()
        .enumerate()
        .map(|(i, ps)| {
            ps.iter()
                .enumerate()
                .map(|(j, plan)| match plan {
                    Plan::Direct(_) => (direct.get(&(i, j)).cloned().unwrap_or(Presence::Declared), vec![]),
                    Plan::Paths(paths) => {
                        let ps: Vec<(String, Presence)> = paths
                            .iter()
                            .enumerate()
                            .map(|(k, path)| {
                                let p = presence::path_presence(&path.hop, remote.get(&(i, j, k)), ble.as_ref());
                                (path.via.clone(), p)
                            })
                            .collect();
                        // on ties prefer the first declared path (rev + max_by_key keeps the last max)
                        let best = ps.iter().rev().max_by_key(|(_, p)| p.rank());
                        let overall = match best {
                            Some((via, p)) if p.is_up() => Presence::Present { via: format!("da {via}") },
                            Some((via, Presence::Reachable { .. })) => Presence::Reachable { via: format!("da {via}") },
                            Some((_, Presence::Absent { .. })) => {
                                Presence::Absent { via: "nessun percorso attivo".into() }
                            }
                            _ => Presence::Declared,
                        };
                        (overall, ps)
                    }
                })
                .collect()
        })
        .collect();

    let st = Style { color: std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none() };
    let name_w = loops.iter().flat_map(|(_, l)| l.resources.keys()).map(|k| k.chars().count()).max().unwrap_or(0);
    let kind_w = loops
        .iter()
        .flat_map(|(_, l)| l.resources.values())
        .map(|r| r.kind.as_deref().unwrap_or("").chars().count())
        .max()
        .unwrap_or(0);
    // padding must ignore ANSI codes: pad the raw text, then paint it
    let pad = |s: &str, w: usize| format!("{s:<w$}");

    for (i, ((_, lp), res)) in loops.iter().zip(&results).enumerate() {
        if i > 0 {
            println!();
        }
        let up = res.iter().filter(|(p, _)| p.is_up()).count();
        let desc = lp.description.as_deref().map(|d| format!("  {}", st.dim(d))).unwrap_or_default();
        println!("{}{}  {}", st.bold(&lp.name), desc, st.dim(&format!("{up}/{} presenti", res.len())));
        let n = lp.resources.len();
        for (j, ((name, decl), (p, paths))) in lp.resources.iter().zip(res).enumerate() {
            let last = j + 1 == n;
            let (state, via) = st.presence(p);
            let mut kind = decl.kind.clone().unwrap_or_default();
            if decl.mobile {
                kind = format!("{kind}*");
            }
            println!(
                "{} {}  {}  {}  {}",
                st.dim(if last { "└──" } else { "├──" }),
                pad(name, name_w),
                st.dim(&pad(&kind, kind_w + 1)),
                state,
                st.dim(&via),
            );
            let stem = if last { "    " } else { "│   " };
            for (k, (via_node, pp)) in paths.iter().enumerate() {
                let (state, via) = st.presence(pp);
                let br = if k + 1 == paths.len() { "└─" } else { "├─" };
                println!("{}{} {}  {}  {}", st.dim(stem), st.dim(br), pad(&format!("da {via_node}"), name_w + kind_w), state, st.dim(&via));
            }
        }
        if n == 0 {
            println!("{}", st.dim("└── (nessuna risorsa dichiarata)"));
        }
    }
    if loops.iter().any(|(_, l)| l.resources.values().any(|r| r.mobile)) {
        println!("\n{}", st.dim("* nodo mobile: raggiungibile dai nodi indicati in `via`"));
    }
    Ok(())
}

fn init(path: &std::path::Path) -> Result<()> {
    let path = std::fs::canonicalize(path).with_context(|| format!("{} does not exist", path.display()))?;
    let loops = declaration::load_all(&path)?;
    let cfg = config_file().context("cannot locate the config directory")?;
    std::fs::create_dir_all(cfg.parent().unwrap())?;
    std::fs::write(&cfg, format!("{}\n", path.display()))?;
    println!("repository: {} ({} loop)", path.display(), loops.len());
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match &cli.cmd {
        Cmd::Init { path } => init(path),
        Cmd::Ls { loops, offline } => ls(&cli, loops, *offline),
    }
}

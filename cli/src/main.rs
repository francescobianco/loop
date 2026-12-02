//! `loop` — command line of the Loop personal distributed ecosystem.

mod declaration;
mod hosts;
mod presence;

use std::io::IsTerminal;
use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};

use hosts::HostsFile;
use presence::{Presence, Thread};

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

    // Probe every resource of every loop in parallel.
    let presences: Vec<Vec<Presence>> = std::thread::scope(|s| {
        let handles: Vec<Vec<_>> = loops
            .iter()
            .map(|(_, l)| {
                l.resources
                    .keys()
                    .map(|name| {
                        let thread = presence::thread_for(name, &hosts, &hostname);
                        s.spawn(move || match (&thread, offline) {
                            (Thread::Tcp { host, port, source }, true) => {
                                Presence::Reachable { via: format!("{source} → {host}:{port}") }
                            }
                            _ => presence::probe(&thread),
                        })
                    })
                    .collect()
            })
            .collect();
        handles
            .into_iter()
            .map(|hs| hs.into_iter().map(|h| h.join().unwrap_or(Presence::Declared)).collect())
            .collect()
    });

    let st = Style { color: std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none() };
    let name_w = loops.iter().flat_map(|(_, l)| l.resources.keys()).map(|k| k.chars().count()).max().unwrap_or(0);
    let kind_w = loops
        .iter()
        .flat_map(|(_, l)| l.resources.values())
        .map(|r| r.kind.as_deref().unwrap_or("").chars().count())
        .max()
        .unwrap_or(0);

    for (i, ((_, lp), pres)) in loops.iter().zip(&presences).enumerate() {
        if i > 0 {
            println!();
        }
        let up = pres.iter().filter(|p| matches!(p, Presence::Local | Presence::Present { .. })).count();
        let desc = lp.description.as_deref().map(|d| format!("  {}", st.dim(d))).unwrap_or_default();
        println!("{}{}  {}", st.bold(&lp.name), desc, st.dim(&format!("{up}/{} presenti", pres.len())));
        let n = lp.resources.len();
        for (j, ((name, res), p)) in lp.resources.iter().zip(pres).enumerate() {
            let branch = if j + 1 == n { "└──" } else { "├──" };
            let (state, via) = st.presence(p);
            let kind = res.kind.as_deref().unwrap_or("");
            println!(
                "{} {:<name_w$}  {:<kind_w$}  {}  {}",
                st.dim(branch),
                name,
                st.dim(kind),
                state,
                st.dim(&via),
                name_w = name_w,
                // padding must ignore ANSI codes: pad the raw text, then dim it
                kind_w = kind_w + if st.color { 8 } else { 0 },
            );
        }
        if n == 0 {
            println!("{}", st.dim("└── (nessuna risorsa dichiarata)"));
        }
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

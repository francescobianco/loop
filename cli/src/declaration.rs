//! Loop declarations: one YAML file per loop in the `myloop` repository.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use indexmap::IndexMap;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[allow(dead_code)] // declared attributes not used by every command yet
pub struct Loop {
    #[serde(rename = "loop")]
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub owner: Option<String>,
    #[serde(default)]
    pub resources: IndexMap<String, Resource>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)] // declared attributes not used by every command yet
pub struct Resource {
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// A mobile resource has no fixed address: it is reached through nearby nodes.
    #[serde(default)]
    pub mobile: bool,
    /// How the resource is reached from the nodes in `via` (e.g. `ble`).
    #[serde(default)]
    pub link: Option<String>,
    /// Name the device advertises over Bluetooth Low Energy.
    #[serde(default)]
    pub ble_name: Option<String>,
    /// Declared nodes that can reach this resource (bridges).
    #[serde(default)]
    pub via: Vec<String>,
    /// Any other declared attribute (os, provider, model, hints, ...).
    #[serde(flatten)]
    pub extra: IndexMap<String, serde_yaml::Value>,
}

/// Every `*.yaml` / `*.yml` file at the top level of the repository is a loop.
pub fn load_all(repo: &Path) -> Result<Vec<(PathBuf, Loop)>> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(repo)
        .with_context(|| format!("cannot read loop repository {}", repo.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && matches!(p.extension().and_then(|e| e.to_str()), Some("yaml" | "yml")))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let text = std::fs::read_to_string(&p)?;
            let lp: Loop = serde_yaml::from_str(&text).with_context(|| format!("invalid loop file {}", p.display()))?;
            Ok((p, lp))
        })
        .collect()
}

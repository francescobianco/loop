//! Reader for `~/.hosts` (dothosts specification v1).
//! https://github.com/francescobianco/dothosts

use std::path::{Path, PathBuf};

use indexmap::IndexMap;

#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub fields: IndexMap<String, String>,
}

impl Record {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields.get(key).map(String::as_str)
    }
    pub fn host(&self) -> Option<&str> {
        self.get("host")
    }
    pub fn name(&self) -> Option<&str> {
        self.get("name")
    }
}

#[derive(Debug, Default)]
pub struct HostsFile {
    pub path: Option<PathBuf>,
    pub records: Vec<Record>,
    /// Set when the file is readable by group or others.
    pub insecure_mode: Option<u32>,
}

impl HostsFile {
    pub fn default_path() -> Option<PathBuf> {
        if let Some(p) = std::env::var_os("HOSTS_FILE") {
            return Some(PathBuf::from(p));
        }
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".hosts"))
    }

    /// Loads the file; a missing file is an empty source, not an error.
    pub fn load(path: Option<PathBuf>) -> std::io::Result<Self> {
        let Some(path) = path else { return Ok(Self::default()) };
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        Ok(Self { insecure_mode: insecure_mode(&path), records: parse(&text), path: Some(path) })
    }

    /// First record whose `name` is exactly `name`.
    pub fn by_name(&self, name: &str) -> Option<&Record> {
        self.records.iter().find(|r| r.name() == Some(name))
    }
}

pub fn parse(text: &str) -> Vec<Record> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|line| {
            let mut fields = IndexMap::new();
            for field in line.split_whitespace() {
                if let Some((k, v)) = field.split_once('=') {
                    fields.entry(k.to_string()).or_insert_with(|| v.to_string());
                }
            }
            fields.contains_key("host").then_some(Record { fields })
        })
        .collect()
}

#[cfg(unix)]
fn insecure_mode(path: &Path) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(path).ok()?.permissions().mode() & 0o777;
    (mode & 0o077 != 0).then_some(mode)
}

#[cfg(not(unix))]
fn insecure_mode(_: &Path) -> Option<u32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "
# comment
host=0.0.0.0        name=local
host=203.0.113.7    name=vps      user=root password=a=b=c
host=github.com     name=gh       user=alice
host=github.com     name=gh:work  user=alice-work
host=198.51.100.1                 user=root extra_key=x
name=nohost user=bob
host=203.0.113.9    name=vps      user=second
";

    #[test]
    fn parses_records_and_skips_comments_and_hostless_lines() {
        let recs = parse(SAMPLE);
        assert_eq!(recs.len(), 6);
        assert_eq!(recs[4].get("extra_key"), Some("x"));
        assert_eq!(recs[4].name(), None);
    }

    #[test]
    fn value_keeps_everything_after_first_equals() {
        let recs = parse(SAMPLE);
        assert_eq!(recs[1].get("password"), Some("a=b=c"));
    }

    #[test]
    fn lookup_by_name_is_exact_and_first_wins() {
        let hf = HostsFile { records: parse(SAMPLE), ..Default::default() };
        assert_eq!(hf.by_name("vps").unwrap().get("user"), Some("root"));
        assert_eq!(hf.by_name("gh:work").unwrap().get("user"), Some("alice-work"));
        assert!(hf.by_name("gh:").is_none());
    }
}

//! `ssh-links.json`: the SSH names the user said are one computer, and the pairs they said are not (docs/plan/done/ssh-one-machine.md § 4.1).

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const SCHEMA: u32 = 1;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Link {
    pub names: Vec<String>,
    /// The pinned name; empty picks the route automatically.
    #[serde(default, rename = "use")]
    pub pin: String,
}

#[derive(Serialize, Deserialize)]
struct LinksFile {
    schema: u32,
    #[serde(default)]
    links: Vec<Link>,
    #[serde(default)]
    apart: Vec<(String, String)>,
}

#[derive(Serialize, Debug)]
pub struct LoadedLinks {
    /// "ok" | "missing" | "corrupt"
    pub status: &'static str,
    pub links: Vec<Link>,
    pub apart: Vec<(String, String)>,
}

impl LoadedLinks {
    fn empty(status: &'static str) -> Self {
        LoadedLinks {
            status,
            links: Vec::new(),
            apart: Vec::new(),
        }
    }
}

fn links_path() -> Result<PathBuf, String> {
    Ok(crate::app_paths::app_data_dir()?.join("ssh-links.json"))
}

pub(crate) fn link_of<'a>(links: &'a [Link], name: &str) -> Option<&'a Link> {
    links.iter().find(|l| l.names.iter().any(|n| n == name))
}

/// Every name reaches `ssh` as an argument, so a hand-edited file passes the same checks as a save.
fn validate(links: &[Link], apart: &[(String, String)]) -> Result<(), String> {
    let check = |name: &str| {
        if name.is_empty() {
            return Err("An SSH name cannot be empty".to_string());
        }
        crate::system::validate_remote_host(name)
    };
    let mut linked = HashSet::new();
    for link in links {
        if link.names.len() < 2 {
            return Err("A link needs at least two SSH names".to_string());
        }
        for name in &link.names {
            check(name)?;
            if !linked.insert(name.as_str()) {
                return Err(format!("'{}' is already in a link", name));
            }
        }
        if !link.pin.is_empty() && !link.names.contains(&link.pin) {
            return Err(format!("'{}' is not one of the linked names", link.pin));
        }
    }
    for (a, b) in apart {
        check(a)?;
        check(b)?;
    }
    Ok(())
}

pub(crate) fn load_from(path: &Path) -> LoadedLinks {
    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return LoadedLinks::empty("missing"),
        Err(_) => return LoadedLinks::empty("corrupt"),
    };
    match serde_json::from_str::<LinksFile>(&content) {
        Ok(f) if f.schema == SCHEMA && validate(&f.links, &f.apart).is_ok() => LoadedLinks {
            status: "ok",
            links: f.links,
            apart: f.apart,
        },
        _ => LoadedLinks::empty("corrupt"),
    }
}

pub(crate) fn save_to(
    path: &Path,
    links: Vec<Link>,
    apart: Vec<(String, String)>,
) -> Result<(), String> {
    validate(&links, &apart)?;
    if load_from(path).status == "corrupt" {
        return Err(format!(
            "{} could not be read, so it was left untouched. Fix or remove it, then try again.",
            path.display()
        ));
    }
    let file = LinksFile {
        schema: SCHEMA,
        links,
        apart,
    };
    let json =
        serde_json::to_string_pretty(&file).map_err(|e| format!("ssh links serialize: {}", e))?;
    crate::system::write_atomic(path, &json)
}

/// The links as they stand on disk now; an unreadable app data dir counts as a corrupt file.
pub(crate) fn current() -> LoadedLinks {
    links_path().map_or_else(|_| LoadedLinks::empty("corrupt"), |p| load_from(&p))
}

pub(crate) fn save(links: Vec<Link>, apart: Vec<(String, String)>) -> Result<(), String> {
    save_to(&links_path()?, links, apart)
}

#[tauri::command]
pub fn load_ssh_links() -> LoadedLinks {
    current()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    fn link(names: &[&str], pin: &str) -> Link {
        Link {
            names: names.iter().map(|n| n.to_string()).collect(),
            pin: pin.to_string(),
        }
    }

    #[test]
    fn save_refuses_an_invalid_link_and_writes_nothing() {
        let dir = TestDir::new("ssh-links", "refusals");
        let path = dir.join("ssh-links.json");
        let cases = [
            vec![link(&["a"], "")],
            vec![link(&["a", "b"], ""), link(&["b", "c"], "")],
            vec![link(&["a", "a"], "")],
            vec![link(&["a", "b"], "c")],
            vec![link(&["a", "-oProxyCommand=x"], "")],
            vec![link(&["a", ""], "")],
        ];
        for links in cases {
            assert!(
                save_to(&path, links.clone(), vec![]).is_err(),
                "{links:?} must be refused"
            );
        }
        assert!(save_to(&path, vec![], vec![("a".into(), "b c".into())]).is_err());
        assert_eq!(load_from(&path).status, "missing");

        save_to(
            &path,
            vec![link(&["a", "b"], "b")],
            vec![("c".into(), "d".into())],
        )
        .unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded.status, "ok");
        assert_eq!(loaded.links, vec![link(&["a", "b"], "b")]);
        assert_eq!(loaded.apart, vec![("c".to_string(), "d".to_string())]);
    }

    #[test]
    fn a_corrupt_file_reads_as_no_links_and_is_never_overwritten() {
        let dir = TestDir::new("ssh-links", "corrupt");
        let path = dir.join("ssh-links.json");
        std::fs::write(&path, "{ not json").unwrap();

        let loaded = load_from(&path);
        assert_eq!(loaded.status, "corrupt");
        assert!(loaded.links.is_empty());
        assert!(save_to(&path, vec![link(&["a", "b"], "")], vec![]).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
    }
}

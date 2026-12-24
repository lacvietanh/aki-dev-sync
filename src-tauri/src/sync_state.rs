//! Per-(project, host) sync state: `~/.aki/devsync/state/<project_id>/<host>/{baseline.json,last_sync.json}`.
//!
//! THE DECISION THIS FILE IMPLEMENTS (docs/plan/done/settings-and-state-layout.md): sync state belongs to a
//! (project, host) PAIR, not to a project alone - a baseline written against one host is read back against
//! another only across names of one link that still share a host key (docs/research/akidevsync-project-config-scope-2.md § F1/Evidence). This is the
//! sole owner of that directory: writes are scoped to exactly one (id, host) (deleting a project removes its whole `state/<id>/`), per the
//! CLAUDE.md multi-entity guard - writing one pair's state must leave every other pair's files untouched. The two shared reads span the names of one link that still share a host key.
//!
//! `baseline.json` also carries the `remote_path` it was recorded against (not just the file map): a
//! target whose `remote_path` changed since the baseline was written is treated as having NO baseline by
//! the caller (sync.rs), since the ancestor is someone else's tree.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// One (project, host) pair's last common state.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Baseline {
    #[serde(default)]
    pub remote_path: String,
    #[serde(default)]
    pub files: HashMap<String, u64>,
}

/// One (project, host) pair's most recent sync outcome - the state moved out of `SyncProject.last_sync_*`.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LastSync {
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub time: u64,
    #[serde(default)]
    pub status: String,
}

/// Boot-hydrate shape: which host this was, alongside the outcome, so JS can render the newest one per project.
#[derive(Serialize, Clone, Debug)]
pub struct LastSyncWithHost {
    pub host: String,
    pub action: String,
    pub time: u64,
    pub status: String,
}

#[cfg(test)]
static TEST_STATE_ROOT: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Fails loudly (coding.C1) instead of silently degrading to `temp_dir()`: a fallback there would write
/// sync state to a directory that is cleared on reboot, with no error surfaced anywhere (N2).
fn state_root() -> Result<PathBuf, String> {
    #[cfg(test)]
    {
        if let Some(dir) = TEST_STATE_ROOT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
        {
            return Ok(dir);
        }
    }
    Ok(crate::app_paths::app_data_dir()?.join("state"))
}

/// The one place `state/<id>/<host>/` is spelled; callers validate `host`, and `project_id` is validated here (N1) since every path funnels through.
fn pair_dir(project_id: &str, host: &str) -> Result<PathBuf, String> {
    validate_state_id(project_id)?;
    if host.is_empty() {
        return Err("host must not be empty".to_string());
    }
    Ok(state_root()?.join(project_id).join(host))
}

/// Exactly one plain segment: `Path::join` with an absolute id replaces the base, aiming `delete_project_state`'s `remove_dir_all` anywhere.
fn validate_state_id(id: &str) -> Result<(), String> {
    crate::projects::validate_path_segment("project_id", id)?;
    if id.is_empty()
        || id.starts_with('.')
        || !id
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(format!(
            "Invalid project_id '{}': one plain path segment expected",
            id
        ));
    }
    Ok(())
}

fn baseline_path(project_id: &str, host: &str) -> Result<PathBuf, String> {
    Ok(pair_dir(project_id, host)?.join("baseline.json"))
}

fn last_sync_path(project_id: &str, host: &str) -> Result<PathBuf, String> {
    Ok(pair_dir(project_id, host)?.join("last_sync.json"))
}

pub fn read_baseline(project_id: &str, host: &str) -> Option<Baseline> {
    let content = std::fs::read_to_string(baseline_path(project_id, host).ok()?).ok()?;
    serde_json::from_str(&content).ok()
}

pub fn write_baseline(project_id: &str, host: &str, baseline: &Baseline) -> Result<(), String> {
    let path = baseline_path(project_id, host)?;
    let json = serde_json::to_string(baseline).map_err(|e| format!("baseline serialize: {}", e))?;
    crate::system::write_atomic(&path, &json)
}

pub fn read_last_sync(project_id: &str, host: &str) -> Option<LastSync> {
    let content = std::fs::read_to_string(last_sync_path(project_id, host).ok()?).ok()?;
    serde_json::from_str(&content).ok()
}

/// The newest `baseline.json` among `names`; the file's mtime orders them.
fn newest_baseline(project_id: &str, names: &[String]) -> Option<Baseline> {
    names
        .iter()
        .filter_map(|name| {
            let written = std::fs::metadata(baseline_path(project_id, name).ok()?)
                .and_then(|m| m.modified())
                .ok()?;
            Some((written, read_baseline(project_id, name)?))
        })
        .max_by_key(|(written, _)| *written)
        .map(|(_, baseline)| baseline)
}

/// The newest real successful transfer among `names`, else whatever `host` itself last recorded.
fn newest_success(project_id: &str, host: &str, names: &[String]) -> Option<LastSync> {
    names
        .iter()
        .filter_map(|name| read_last_sync(project_id, name))
        .filter(|l| l.status == "success" && !l.action.contains("(Dry)"))
        .max_by_key(|l| l.time)
        .or_else(|| read_last_sync(project_id, host))
}

/// The baseline of `host` or of another name of the same computer (docs/plan/done/ssh-one-machine.md § 4.2).
pub fn read_shared_baseline(project_id: &str, host: &str) -> Option<Baseline> {
    newest_baseline(project_id, &crate::ssh_route::history_names(host))
}

pub fn read_shared_last_sync(project_id: &str, host: &str) -> Option<LastSync> {
    newest_success(project_id, host, &crate::ssh_route::history_names(host))
}

pub fn write_last_sync_blocking(
    project_id: &str,
    host: &str,
    entry: &LastSync,
) -> Result<(), String> {
    let path = last_sync_path(project_id, host)?;
    let json = serde_json::to_string(entry).map_err(|e| format!("last_sync serialize: {}", e))?;
    crate::system::write_atomic(&path, &json)
}

/// Local, fast, app-data-only file I/O (no network mount involved - `local_path` is never touched here),
/// so this stays a plain sync command per stack-tauri A1's "not this bug class" carve-out.
#[tauri::command]
pub fn write_last_sync(
    project_id: String,
    host: String,
    action: String,
    time: u64,
    status: String,
) -> Result<(), String> {
    crate::system::validate_remote_host(&host)?;
    write_last_sync_blocking(
        &project_id,
        &host,
        &LastSync {
            action,
            time,
            status,
        },
    )
}

/// One (project, computer) read for delete-preview auto-approval: a newer sync to another computer must never suppress this one's confirmation (N-e, docs/plan/done/settings-and-state-layout.md).
#[tauri::command]
pub async fn read_last_sync_for_host(
    project_id: String,
    host: String,
) -> Result<Option<LastSync>, String> {
    crate::system::validate_remote_host(&host)?;
    tauri::async_runtime::spawn_blocking(move || read_shared_last_sync(&project_id, &host))
        .await
        .map_err(|e| format!("read_last_sync_for_host task join error: {}", e))
}

/// Boot-hydrate: for each id, the newest `last_sync.json` across every host it has state for
/// ("which host did I last sync with" = the newest `state/<id>/*/last_sync.json`, per the layout plan).
#[tauri::command]
pub async fn read_last_sync_all(
    ids: Vec<String>,
) -> Result<HashMap<String, LastSyncWithHost>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut out = HashMap::new();
        for id in ids {
            let dir = match state_root() {
                Ok(root) => root.join(&id),
                Err(_) => continue,
            };
            let entries = match std::fs::read_dir(&dir) {
                Ok(e) => e,
                Err(_) => continue,
            };
            let mut newest: Option<LastSyncWithHost> = None;
            for entry in entries.flatten() {
                let host = entry.file_name().to_string_lossy().to_string();
                if let Some(ls) = read_last_sync(&id, &host) {
                    let better = newest.as_ref().map(|n| ls.time > n.time).unwrap_or(true);
                    if better {
                        newest = Some(LastSyncWithHost {
                            host,
                            action: ls.action,
                            time: ls.time,
                            status: ls.status,
                        });
                    }
                }
            }
            if let Some(n) = newest {
                out.insert(id, n);
            }
        }
        out
    })
    .await
    .map_err(|e| format!("read_last_sync_all task join error: {}", e))
}

/// Removes only `state/<id>/` (every host of ONE project; B5, docs/plan/done/settings-and-state-layout.md § B); other projects stay byte-identical. Fast local I/O, so a plain `fn`.
#[tauri::command]
pub fn delete_project_state(project_id: String) -> Result<(), String> {
    validate_state_id(&project_id)?;
    let dir = state_root()?.join(&project_id);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("delete_project_state: {}", e))?;
    }
    Ok(())
}

/// One-shot, idempotent migration of legacy targets, remote_path, baselines and last_sync into `state/<id>/<host>/`: docs/plan/done/settings-and-state-layout.md § Migration and § Amendments.
pub fn migrate_settings_and_state(projects: &mut [crate::projects::SyncProject]) -> bool {
    let mut changed = false;
    for p in projects.iter_mut() {
        if p.remote_host.is_empty() || crate::system::validate_remote_host(&p.remote_host).is_err()
        {
            continue;
        }
        if !p.targets.contains_key(&p.remote_host) {
            p.targets.insert(
                p.remote_host.clone(),
                crate::projects::Target {
                    remote_path: String::new(),
                    hooks: Some(p.hooks.clone()),
                },
            );
            changed = true;
        }

        if p.remote_path.trim().is_empty() {
            let lifted = p
                .targets
                .get(&p.remote_host)
                .map(|t| t.remote_path.clone())
                .filter(|v| !v.trim().is_empty())
                .or_else(|| {
                    p.targets
                        .values()
                        .map(|t| t.remote_path.clone())
                        .find(|v| !v.trim().is_empty())
                });
            if let Some(path) = lifted {
                p.remote_path = path;
                changed = true;
            }
        }
        for target in p.targets.values_mut() {
            if !target.remote_path.is_empty() {
                target.remote_path.clear();
                changed = true;
            }
        }

        let host = p
            .last_sync_host
            .clone()
            .unwrap_or_else(|| p.remote_host.clone());
        if host.is_empty() || crate::system::validate_remote_host(&host).is_err() {
            continue;
        }

        // `last_sync_host` names the baseline's host only if the last action was a full real sync (or none); otherwise the baseline stays unfiled, the safe degrade.
        let last_action_wrote_baseline = p.last_sync_action.as_deref().is_none_or(|a| {
            matches!(a, "PUSH" | "PULL") && p.last_sync_status.as_deref() == Some("success")
        });
        if let Some(files) =
            crate::sync::legacy_flat_baseline(&p.id).filter(|_| last_action_wrote_baseline)
        {
            let already_had_state_baseline = read_baseline(&p.id, &host).is_some();
            let write_succeeded = !already_had_state_baseline
                && write_baseline(
                    &p.id,
                    &host,
                    &Baseline {
                        remote_path: p.remote_path.clone(),
                        files,
                    },
                )
                .is_ok();
            if write_succeeded {
                changed = true;
            }
            // Delete the legacy file only once its content is safe elsewhere: a fresher per-host baseline exists or this write landed.
            if already_had_state_baseline || write_succeeded {
                crate::sync::remove_legacy_flat_baseline(&p.id);
            }
        }

        if p.last_sync_action.is_some()
            || p.last_sync_time.is_some()
            || p.last_sync_status.is_some()
        {
            let entry = LastSync {
                action: p.last_sync_action.clone().unwrap_or_default(),
                time: p.last_sync_time.unwrap_or(0),
                status: p.last_sync_status.clone().unwrap_or_default(),
            };
            let newer_already_recorded =
                read_last_sync(&p.id, &host).is_some_and(|existing| existing.time >= entry.time);
            if newer_already_recorded || write_last_sync_blocking(&p.id, &host, &entry).is_ok() {
                p.last_sync_action = None;
                p.last_sync_time = None;
                p.last_sync_status = None;
                p.last_sync_host = None;
                changed = true;
            }
        }
    }
    changed
}

/// Boot entrypoint, run in `setup()` before the logger and any frontend, so every path resolves; returns a one-line summary (docs/plan/done/settings-and-state-layout.md § Migration).
pub fn migrate_settings_and_state_on_boot(app: &tauri::AppHandle) -> String {
    // Load_projects_raw only, never load_projects_blocking - the latter stats/reads project icons under each project's local_path, which can stall on an unmounted/slow mount with no window open yet.
    let mut projects = match crate::projects::load_projects_raw(app) {
        Ok(p) => p,
        Err(e) => {
            return format!(
                "settings/state migration skipped: could not load projects.json: {}",
                e
            )
        }
    };
    if projects.is_empty() {
        return "settings/state migration: no projects".to_string();
    }
    if !migrate_settings_and_state(&mut projects) {
        return "settings/state migration: nothing to migrate".to_string();
    }
    match crate::projects::save_projects(app.clone(), projects) {
        Ok(()) => {
            "settings/state migration: moved remote_host/hooks into per-host targets, lifted any stale per-host remote_path back to the project level, and moved legacy baselines/last_sync into per-host state".to_string()
        }
        Err(e) => format!("settings/state migration: reshaped in memory but save failed: {}", e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::{SyncHooks, SyncProject, Target};
    use crate::test_dir::TestDir;
    use std::collections::BTreeMap;
    use std::sync::{Mutex, MutexGuard};

    // Every test overriding the process-global TEST_STATE_ROOT takes this lock.
    static TEST_SERIAL: Mutex<()> = Mutex::new(());

    /// Self-cleaning scratch app-data dir so tests never touch the real `~/.aki/devsync`.
    struct Scratch {
        _dir: TestDir,
        _guard: MutexGuard<'static, ()>,
    }
    impl Scratch {
        fn new(tag: &str) -> Self {
            let guard = TEST_SERIAL.lock().unwrap_or_else(|e| e.into_inner());
            let dir = TestDir::new("sync-state", tag);
            *TEST_STATE_ROOT.lock().unwrap_or_else(|e| e.into_inner()) = Some(dir.to_path_buf());
            // Also redirect sync.rs's pre-1.32.0 baseline lookups (legacy_flat_baseline / its app-data and pre-1.7.1 fallbacks) into this same scratch dir, never the real home.
            crate::sync::set_test_dirs(
                Some(dir.join("app-data")),
                Some(dir.join("legacy-baselines")),
            );
            Scratch { _dir: dir, _guard: guard }
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            *TEST_STATE_ROOT.lock().unwrap_or_else(|e| e.into_inner()) = None;
            crate::sync::set_test_dirs(None, None);
        }
    }

    /// Seeds a pre-1.32.0 per-project baseline file at the exact path `legacy_flat_baseline` reads,
    /// inside the current `Scratch`'s injected dir (S5) - never the real home.
    fn write_legacy_baseline(project_id: &str, files: &[(&str, u64)]) {
        let path = crate::sync::baseline_path_for_test(project_id);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let map: HashMap<String, u64> = files.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        std::fs::write(&path, serde_json::to_string(&map).unwrap()).unwrap();
    }

    fn make_project(id: &str, remote_host: &str, remote_path: &str) -> SyncProject {
        SyncProject {
            id: id.to_string(),
            name: id.to_string(),
            local_path: format!("/local/{}", id),
            remote_host: remote_host.to_string(),
            remote_path: remote_path.to_string(),
            production_url: None,
            pull_excludes: vec![],
            push_excludes: vec![],
            hooks: SyncHooks {
                pre_pull_cmd: None,
                post_pull_cmd: None,
                pre_push_cmd: None,
                post_push_cmd: None,
                run_hooks_on_remote: false,
                ignore_hook_errors: false,
            },
            last_sync_action: None,
            last_sync_time: None,
            last_sync_host: None,
            dry_run: true,
            sync_git: None,
            delete_on_pull: false,
            delete_on_push: false,
            last_sync_status: None,
            dev_cmd_override: None,
            build_cmd_override: None,
            disabled: false,
            targets: BTreeMap::new(),
            deploy: None,
            tasks: None,
            notes: None,
        }
    }

    #[test]
    fn write_and_read_baseline_round_trips() {
        let _s = Scratch::new("roundtrip");
        let mut files = HashMap::new();
        files.insert("a.txt".to_string(), 100u64);
        write_baseline(
            "proj-a",
            "hostA",
            &Baseline {
                remote_path: "~/app".into(),
                files: files.clone(),
            },
        )
        .unwrap();
        let read = read_baseline("proj-a", "hostA").unwrap();
        assert_eq!(read.remote_path, "~/app");
        assert_eq!(read.files.get("a.txt"), Some(&100u64));
    }

    #[test]
    fn missing_baseline_reads_none() {
        let _s = Scratch::new("missing");
        assert!(read_baseline("no-such-project", "no-such-host").is_none());
    }

    /// A `last_sync.json` missing a key reads as Some with defaults, not None (which `read_last_sync` would make indistinguishable from no file).
    #[test]
    fn last_sync_json_missing_a_key_still_reads() {
        let _s = Scratch::new("last-sync-missing-key");
        let path = last_sync_path("proj-a", "hostA").unwrap();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"action":"PUSH","time":123}"#).unwrap();

        let read = read_last_sync("proj-a", "hostA")
            .expect("a file missing only `status` must still parse");
        assert_eq!(read.action, "PUSH");
        assert_eq!(read.time, 123);
        assert_eq!(
            read.status, "",
            "the missing key must default rather than fail the whole read"
        );
    }

    /// CLAUDE.md multi-entity guard: writing one (id, host) pair must leave every other pair's files
    /// byte-identical - checked across >=2 projects x >=2 hosts.
    #[test]
    fn writing_one_pair_leaves_every_other_pair_byte_identical() {
        let _s = Scratch::new("isolation");
        let pairs = [
            ("proj-a", "hostA"),
            ("proj-a", "hostB"),
            ("proj-b", "hostA"),
            ("proj-b", "hostB"),
        ];
        for (id, host) in pairs {
            let mut files = HashMap::new();
            files.insert(format!("{}-{}.txt", id, host), 1u64);
            write_baseline(
                id,
                host,
                &Baseline {
                    remote_path: format!("~/{}", host),
                    files,
                },
            )
            .unwrap();
            write_last_sync_blocking(
                id,
                host,
                &LastSync {
                    action: "PUSH".into(),
                    time: 1,
                    status: "success".into(),
                },
            )
            .unwrap();
        }
        let before: HashMap<_, _> = pairs
            .iter()
            .map(|(id, host)| {
                (
                    (*id, *host),
                    (
                        std::fs::read_to_string(baseline_path(id, host).unwrap()).unwrap(),
                        std::fs::read_to_string(last_sync_path(id, host).unwrap()).unwrap(),
                    ),
                )
            })
            .collect();

        // Mutate exactly one pair.
        let mut files = HashMap::new();
        files.insert("changed.txt".to_string(), 999u64);
        write_baseline(
            "proj-a",
            "hostA",
            &Baseline {
                remote_path: "~/hostA".into(),
                files,
            },
        )
        .unwrap();
        write_last_sync_blocking(
            "proj-a",
            "hostA",
            &LastSync {
                action: "PULL".into(),
                time: 999,
                status: "success".into(),
            },
        )
        .unwrap();

        for (id, host) in pairs {
            let (b, l) = (
                std::fs::read_to_string(baseline_path(id, host).unwrap()).unwrap(),
                std::fs::read_to_string(last_sync_path(id, host).unwrap()).unwrap(),
            );
            if (id, host) == ("proj-a", "hostA") {
                assert_ne!(
                    b,
                    before[&(id, host)].0,
                    "the targeted pair should have changed"
                );
            } else {
                assert_eq!(
                    b,
                    before[&(id, host)].0,
                    "other pair's baseline must stay byte-identical"
                );
                assert_eq!(
                    l,
                    before[&(id, host)].1,
                    "other pair's last_sync must stay byte-identical"
                );
            }
        }
    }

    #[test]
    fn a_shared_read_takes_the_newest_good_record_and_leaves_the_other_project_alone() {
        let _s = Scratch::new("shared-read");
        let names = ["lan".to_string(), "cloud".to_string()];
        let entry = |action: &str, time, status: &str| LastSync {
            action: action.into(),
            time,
            status: status.into(),
        };
        let baseline = |file: &str| Baseline {
            remote_path: "~/app".into(),
            files: HashMap::from([(file.to_string(), 1)]),
        };
        for id in ["proj-a", "proj-b"] {
            write_baseline(id, "cloud", &baseline("old.txt")).unwrap();
            write_baseline(id, "lan", &baseline("new.txt")).unwrap();
            let older = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
            std::fs::File::options()
                .write(true)
                .open(baseline_path(id, "cloud").unwrap())
                .unwrap()
                .set_modified(older)
                .unwrap();
        }
        write_last_sync_blocking("proj-a", "cloud", &entry("PUSH", 10, "success")).unwrap();
        write_last_sync_blocking("proj-a", "lan", &entry("PUSH", 20, "error")).unwrap();
        write_last_sync_blocking("proj-b", "cloud", &entry("PULL", 30, "success")).unwrap();
        let other_project = || {
            [
                baseline_path("proj-b", "cloud"),
                baseline_path("proj-b", "lan"),
                last_sync_path("proj-b", "cloud"),
            ]
            .map(|p| std::fs::read(p.unwrap()).unwrap())
        };
        let before = other_project();

        let shared = newest_baseline("proj-a", &names).unwrap();
        assert!(shared.files.contains_key("new.txt"), "{:?}", shared.files);
        assert_eq!(newest_success("proj-a", "lan", &names).unwrap().time, 10);
        write_last_sync_blocking("proj-a", "cloud", &entry("PUSH (Dry)", 40, "success")).unwrap();
        let own = newest_success("proj-a", "lan", &names).unwrap();
        assert_eq!(
            (own.time, own.status.as_str()),
            (20, "error"),
            "with no real success the travelled name keeps its own record"
        );
        assert_eq!(other_project(), before);
    }

    /// Deleting one project's state removes only `state/<id>/`; every other project and host stays byte-identical (>=2 x >=2).
    #[test]
    fn deleting_one_project_state_leaves_every_other_project_and_host_byte_identical() {
        let _s = Scratch::new("delete-project-state");
        let pairs = [
            ("proj-a", "hostA"),
            ("proj-a", "hostB"),
            ("proj-b", "hostA"),
            ("proj-b", "hostB"),
        ];
        for (id, host) in pairs {
            let mut files = HashMap::new();
            files.insert(format!("{}-{}.txt", id, host), 1u64);
            write_baseline(
                id,
                host,
                &Baseline {
                    remote_path: format!("~/{}", host),
                    files,
                },
            )
            .unwrap();
            write_last_sync_blocking(
                id,
                host,
                &LastSync {
                    action: "PUSH".into(),
                    time: 1,
                    status: "success".into(),
                },
            )
            .unwrap();
        }
        let untouched: HashMap<_, _> = pairs
            .iter()
            .filter(|(id, _)| *id == "proj-b")
            .map(|(id, host)| {
                (
                    (*id, *host),
                    (
                        std::fs::read_to_string(baseline_path(id, host).unwrap()).unwrap(),
                        std::fs::read_to_string(last_sync_path(id, host).unwrap()).unwrap(),
                    ),
                )
            })
            .collect();

        delete_project_state("proj-a".to_string()).unwrap();

        assert!(!pair_dir("proj-a", "hostA").unwrap().exists());
        assert!(!pair_dir("proj-a", "hostB").unwrap().exists());
        for (id, host) in [("proj-b", "hostA"), ("proj-b", "hostB")] {
            let (b, l) = (
                std::fs::read_to_string(baseline_path(id, host).unwrap()).unwrap(),
                std::fs::read_to_string(last_sync_path(id, host).unwrap()).unwrap(),
            );
            assert_eq!(
                b,
                untouched[&(id, host)].0,
                "other project's baseline must stay byte-identical"
            );
            assert_eq!(
                l,
                untouched[&(id, host)].1,
                "other project's last_sync must stay byte-identical"
            );
        }
    }

    /// B5/N1: a project id with directory traversal must never escape `state/` - deletion is refused, not
    /// silently resolved against some other path.
    #[test]
    fn delete_project_state_rejects_traversal_in_project_id() {
        let _s = Scratch::new("delete-project-state-traversal");
        assert!(delete_project_state("../escaped".to_string()).is_err());
    }

    /// The same traversal guard applies to every read/write path, not only deletion - `pair_dir` is
    /// the one funnel every one of them shares.
    #[test]
    fn write_last_sync_rejects_traversal_in_project_id() {
        let _s = Scratch::new("write-last-sync-traversal");
        let entry = LastSync {
            action: "PUSH".into(),
            time: 1,
            status: "success".into(),
        };
        assert!(write_last_sync_blocking("../escaped", "hostA", &entry).is_err());
    }

    /// 1.32.0 fix: remote_path is a project fact, not per-host - migration creates the target entry (for
    /// hooks) but never copies remote_path into it, and never touches the project's own top-level value.
    #[test]
    fn migration_creates_a_target_entry_without_copying_remote_path_into_it() {
        let _s = Scratch::new("migrate-targets");
        let mut projects = vec![make_project("proj-a", "hostA", "~/app")];
        let changed = migrate_settings_and_state(&mut projects);
        assert!(changed);
        let target = projects[0].targets.get("hostA").unwrap();
        assert_eq!(
            target.remote_path, "",
            "remote_path is never copied into a target"
        );
        assert_eq!(
            projects[0].remote_path, "~/app",
            "the project's own top-level path is untouched"
        );
    }

    /// The 1.32.0 fix: a stale `targets.<host>.remote_path` is lifted onto the project's own field and cleared from the target.
    #[test]
    fn migration_lifts_a_stale_per_host_remote_path_back_onto_the_project() {
        let _s = Scratch::new("migrate-lift-remote-path");
        let mut p = make_project("proj-a", "hostA", "");
        p.targets.insert(
            "hostA".to_string(),
            Target {
                remote_path: "~/from-1.32.0".to_string(),
                hooks: None,
            },
        );
        let mut projects = vec![p];
        let changed = migrate_settings_and_state(&mut projects);
        assert!(changed);
        assert_eq!(projects[0].remote_path, "~/from-1.32.0");
        assert_eq!(
            projects[0].targets.get("hostA").unwrap().remote_path,
            "",
            "cleared so it can never resurface on a later host switch"
        );
    }

    #[test]
    fn migration_keeps_an_existing_target_entrys_hooks_untouched() {
        let _s = Scratch::new("migrate-no-overwrite");
        let mut projects = vec![make_project("proj-a", "hostA", "~/app")];
        projects[0].targets.insert(
            "hostA".to_string(),
            Target {
                remote_path: "~/stale-kept-path".to_string(),
                hooks: Some(SyncHooks {
                    pre_pull_cmd: Some("echo kept".to_string()),
                    ..Default::default()
                }),
            },
        );
        migrate_settings_and_state(&mut projects);
        let target = projects[0].targets.get("hostA").unwrap();
        assert_eq!(
            target.hooks.as_ref().unwrap().pre_pull_cmd.as_deref(),
            Some("echo kept"),
            "an existing target's hooks are never overwritten"
        );
        assert_eq!(
            target.remote_path, "",
            "stale remote_path is cleared even on an existing target"
        );
    }

    #[test]
    fn migration_moves_last_sync_fields_into_state_and_clears_them() {
        let _s = Scratch::new("migrate-last-sync");
        let mut p = make_project("proj-a", "hostA", "~/app");
        p.last_sync_action = Some("PUSH".to_string());
        p.last_sync_time = Some(12345);
        p.last_sync_status = Some("success".to_string());
        p.last_sync_host = Some("hostA".to_string());
        let mut projects = vec![p];

        migrate_settings_and_state(&mut projects);

        assert!(projects[0].last_sync_action.is_none());
        assert!(projects[0].last_sync_time.is_none());
        assert!(projects[0].last_sync_status.is_none());
        assert!(projects[0].last_sync_host.is_none());
        let ls = read_last_sync("proj-a", "hostA").unwrap();
        assert_eq!(ls.action, "PUSH");
        assert_eq!(ls.time, 12345);
        assert_eq!(ls.status, "success");
    }

    /// Idempotency proven by bytes, not just the returned bool - a second run must leave every
    /// written file byte-identical to the first run's output, across >=2 projects x >=2 hosts.
    #[test]
    fn migration_is_idempotent_and_second_run_leaves_files_byte_identical() {
        let _s = Scratch::new("migrate-idempotent-bytes");
        write_legacy_baseline("proj-a", &[("a.txt", 1)]);
        write_legacy_baseline("proj-b", &[("b.txt", 2)]);

        let mut pa = make_project("proj-a", "hostA", "~/app-a");
        pa.last_sync_action = Some("PUSH".to_string());
        pa.last_sync_time = Some(1);
        pa.last_sync_status = Some("success".to_string());
        let pb = make_project("proj-b", "hostB", "~/app-b");
        let mut projects = vec![pa, pb];

        let first = migrate_settings_and_state(&mut projects);
        assert!(first);

        let snapshot = |projects: &[SyncProject]| {
            (
                serde_json::to_string(projects).unwrap(),
                std::fs::read_to_string(baseline_path("proj-a", "hostA").unwrap()).unwrap(),
                std::fs::read_to_string(baseline_path("proj-b", "hostB").unwrap()).unwrap(),
                std::fs::read_to_string(last_sync_path("proj-a", "hostA").unwrap()).unwrap(),
            )
        };
        let before = snapshot(&projects);

        let second = migrate_settings_and_state(&mut projects);
        assert!(
            !second,
            "a second run must be a no-op once targets and state already exist"
        );
        assert_eq!(
            snapshot(&projects),
            before,
            "a no-op second run must leave every file byte-identical"
        );
    }

    /// An existing state baseline is never overwritten: a fresher per-host baseline survives a legacy flat one still on disk.
    #[test]
    fn migration_leaves_a_legacy_baseline_unfiled_when_the_last_action_was_not_a_full_real_sync() {
        let _s = Scratch::new("migrate-unfiled");
        for (action, status) in [
            ("PUSH (Dry)", "success"),
            ("PUSH SPECIAL", "success"),
            ("PUSH", "error"),
        ] {
            write_legacy_baseline("proj-dry", &[("a.txt", 1)]);
            let mut p = make_project("proj-dry", "hostB", "~/app");
            p.last_sync_action = Some(action.to_string());
            p.last_sync_time = Some(5);
            p.last_sync_status = Some(status.to_string());
            p.last_sync_host = Some("hostB".to_string());
            migrate_settings_and_state(&mut [p]);
            assert!(
                read_baseline("proj-dry", "hostB").is_none(),
                "{action}/{status}: baseline must not be filed under a host it never described"
            );
        }
    }

    #[test]
    fn migration_skips_a_project_with_no_remote_host_entirely() {
        let _s = Scratch::new("migrate-nohost");
        let mut p = make_project("proj-nohost", "", "~/app");
        p.last_sync_action = Some("PUSH".to_string());
        p.last_sync_time = Some(5);
        p.last_sync_status = Some("success".to_string());
        let mut projects = [p];
        migrate_settings_and_state(&mut projects);
        assert!(projects[0].targets.is_empty(), "no targets[\"\"] entry");
        assert_eq!(
            projects[0].last_sync_time,
            Some(5),
            "last_sync fields stay put until a host exists"
        );
    }

    #[test]
    fn a_project_id_must_be_one_plain_segment() {
        assert!(validate_state_id("project-1788493482805").is_ok());
        assert!(validate_state_id("www-akinet.me").is_ok());
        for bad in ["", "/Users/aki", "a/b", "..", ".hidden", "a\\b"] {
            assert!(validate_state_id(bad).is_err(), "{bad:?} must be rejected");
        }
        assert!(delete_project_state("/tmp".to_string()).is_err());
    }

    #[test]
    fn migration_never_overwrites_an_existing_state_baseline() {
        let _s = Scratch::new("migrate-no-overwrite-state-baseline");
        let fresh = Baseline {
            remote_path: "~/app".to_string(),
            files: HashMap::from([("fresh.txt".to_string(), 999u64)]),
        };
        write_baseline("proj-a", "hostA", &fresh).unwrap();
        write_legacy_baseline("proj-a", &[("stale.txt", 1)]);

        let mut projects = vec![make_project("proj-a", "hostA", "~/app")];
        migrate_settings_and_state(&mut projects);

        let after = read_baseline("proj-a", "hostA").unwrap();
        assert_eq!(after.files.get("fresh.txt"), Some(&999u64));
        assert!(
            !after.files.contains_key("stale.txt"),
            "the legacy baseline must not have overwritten the existing state baseline"
        );
    }

    /// A failed `write_baseline` with no per-host baseline must keep the legacy one; a directory at `baseline.json` makes the rename fail.
    #[test]
    fn migration_keeps_the_legacy_baseline_when_the_state_write_fails() {
        let _s = Scratch::new("migrate-keep-legacy-on-failed-write");
        write_legacy_baseline("proj-a", &[("a.txt", 1)]);

        let blocked_path = baseline_path("proj-a", "hostA").unwrap();
        std::fs::create_dir_all(&blocked_path).unwrap();

        // Target pre-populated in its steady state, so only the baseline-write outcome can flip `changed`.
        let mut p = make_project("proj-a", "hostA", "~/app");
        p.targets.insert(
            "hostA".to_string(),
            Target {
                remote_path: String::new(),
                hooks: None,
            },
        );
        let mut projects = vec![p];
        let changed = migrate_settings_and_state(&mut projects);

        assert!(!changed, "a failed state write must not report a change");
        assert!(
            read_baseline("proj-a", "hostA").is_none(),
            "the blocked path holds no readable baseline"
        );
        assert!(
            crate::sync::legacy_flat_baseline("proj-a").is_some(),
            "the legacy file must survive a failed write instead of being deleted with its content nowhere else"
        );
    }

    /// The migration test suite's multi-entity coverage, exercised on the one function that rewrites
    /// state for every project at once (not just the pure per-pair writers already covered above).
    #[test]
    fn migration_moves_legacy_flat_baselines_across_two_projects_and_two_hosts() {
        let _s = Scratch::new("migrate-legacy-baseline-2x2");
        write_legacy_baseline("proj-a", &[("a.txt", 1)]);
        write_legacy_baseline("proj-b", &[("b.txt", 2)]);

        let mut projects = vec![
            make_project("proj-a", "hostA", "~/app-a"),
            make_project("proj-b", "hostB", "~/app-b"),
        ];
        let changed = migrate_settings_and_state(&mut projects);
        assert!(changed);

        let ba = read_baseline("proj-a", "hostA").unwrap();
        assert_eq!(ba.remote_path, "~/app-a");
        assert_eq!(ba.files.get("a.txt"), Some(&1u64));

        let bb = read_baseline("proj-b", "hostB").unwrap();
        assert_eq!(bb.remote_path, "~/app-b");
        assert_eq!(bb.files.get("b.txt"), Some(&2u64));

        assert!(
            crate::sync::legacy_flat_baseline("proj-a").is_none(),
            "legacy file must be removed after moving"
        );
        assert!(
            crate::sync::legacy_flat_baseline("proj-b").is_none(),
            "legacy file must be removed after moving"
        );
    }

    /// State on a second host stays untouched across two runs: migration only touches the active host's pair.
    #[test]
    fn migration_leaves_pre_existing_second_host_state_byte_identical_across_two_runs() {
        let _s = Scratch::new("migrate-2x2-second-host-untouched");
        write_legacy_baseline("proj-a", &[("a.txt", 1)]);
        write_legacy_baseline("proj-b", &[("b.txt", 2)]);

        // Pre-existing state on a host other than each project's active remote_host.
        write_baseline(
            "proj-a",
            "hostB",
            &Baseline {
                remote_path: "~/old-a".into(),
                files: HashMap::from([("old-a.txt".to_string(), 5u64)]),
            },
        )
        .unwrap();
        write_last_sync_blocking(
            "proj-a",
            "hostB",
            &LastSync {
                action: "PULL".into(),
                time: 5,
                status: "success".into(),
            },
        )
        .unwrap();
        write_baseline(
            "proj-b",
            "hostA",
            &Baseline {
                remote_path: "~/old-b".into(),
                files: HashMap::from([("old-b.txt".to_string(), 6u64)]),
            },
        )
        .unwrap();
        write_last_sync_blocking(
            "proj-b",
            "hostA",
            &LastSync {
                action: "PUSH".into(),
                time: 6,
                status: "success".into(),
            },
        )
        .unwrap();

        let untouched_snapshot = || {
            (
                std::fs::read_to_string(baseline_path("proj-a", "hostB").unwrap()).unwrap(),
                std::fs::read_to_string(last_sync_path("proj-a", "hostB").unwrap()).unwrap(),
                std::fs::read_to_string(baseline_path("proj-b", "hostA").unwrap()).unwrap(),
                std::fs::read_to_string(last_sync_path("proj-b", "hostA").unwrap()).unwrap(),
            )
        };
        let before = untouched_snapshot();

        let mut projects = vec![
            make_project("proj-a", "hostA", "~/app-a"),
            make_project("proj-b", "hostB", "~/app-b"),
        ];
        assert!(
            migrate_settings_and_state(&mut projects),
            "first run must move the active-host legacy baselines"
        );
        assert_eq!(
            untouched_snapshot(),
            before,
            "pre-existing second-host state must survive the first run byte-identical"
        );

        assert!(
            !migrate_settings_and_state(&mut projects),
            "a second run must be a no-op"
        );
        assert_eq!(
            untouched_snapshot(),
            before,
            "pre-existing second-host state must survive the second run byte-identical too"
        );

        assert_eq!(
            read_baseline("proj-a", "hostA").unwrap().files.get("a.txt"),
            Some(&1u64)
        );
        assert_eq!(
            read_baseline("proj-b", "hostB").unwrap().files.get("b.txt"),
            Some(&2u64)
        );
    }

    /// Load -> save must never bring `last_sync_*` back once migrated (1.13.0 sync_git lesson).
    #[test]
    fn migrated_project_round_trips_through_json_without_last_sync_fields() {
        let _s = Scratch::new("load-save");
        let mut p = make_project("proj-a", "hostA", "~/app");
        p.last_sync_action = Some("PUSH".to_string());
        p.last_sync_time = Some(1);
        p.last_sync_status = Some("success".to_string());
        let mut projects = vec![p];
        migrate_settings_and_state(&mut projects);

        let json = serde_json::to_string(&projects[0]).unwrap();
        assert!(!json.contains("last_sync_action"));
        assert!(!json.contains("last_sync_time"));
        assert!(!json.contains("last_sync_status"));
        assert!(!json.contains("last_sync_host"));

        let reloaded: SyncProject = serde_json::from_str(&json).unwrap();
        assert!(reloaded.last_sync_action.is_none());
    }

    /// Rehearsal against a COPY of a real `~/.aki/devsync` (release.B5), run by `scripts/rehearse-settings-migration.sh`; `#[ignore]`, panics without its env var.
    #[test]
    #[ignore]
    fn rehearse_migration_against_a_real_devsync_copy() {
        let root = match std::env::var("AKI_REHEARSAL_DEVSYNC_COPY") {
            Ok(v) if !v.trim().is_empty() => PathBuf::from(v),
            _ => panic!(
                "AKI_REHEARSAL_DEVSYNC_COPY must be set to a devsync COPY directory - never run this test bare; use scripts/rehearse-settings-migration.sh"
            ),
        };
        assert!(
            root.is_dir(),
            "AKI_REHEARSAL_DEVSYNC_COPY does not exist or is not a directory: {}",
            root.display()
        );
        let legacy_baselines_dir = match std::env::var("AKI_REHEARSAL_LEGACY_BASELINES_COPY") {
            Ok(v) if !v.trim().is_empty() => PathBuf::from(v),
            _ => root.join("no-such-legacy-baselines-dir"),
        };

        *TEST_STATE_ROOT.lock().unwrap_or_else(|e| e.into_inner()) = Some(root.join("state"));
        crate::sync::set_test_dirs(Some(root.clone()), Some(legacy_baselines_dir));

        let projects_json_path = root.join("projects.json");
        let backup_raw = std::fs::read_to_string(&projects_json_path)
            .unwrap_or_else(|e| panic!("cannot read {}: {}", projects_json_path.display(), e));
        let mut projects: Vec<SyncProject> =
            serde_json::from_str(&backup_raw).unwrap_or_else(|e| {
                panic!(
                    "{} did not parse as Vec<SyncProject>: {}",
                    projects_json_path.display(),
                    e
                )
            });

        let backup_total = projects.len();
        let mut per_host: HashMap<String, u32> = HashMap::new();
        let mut empty_host = 0u32;
        let mut had_legacy_baseline: Vec<(String, String)> = Vec::new(); // (id, host used for the move)
        let mut predicted_seed = 0u32;
        for p in &projects {
            if p.remote_host.trim().is_empty() {
                empty_host += 1;
            } else {
                *per_host.entry(p.remote_host.clone()).or_insert(0) += 1;
            }
            if crate::sync::legacy_flat_baseline(&p.id).is_some() {
                let host = p
                    .last_sync_host
                    .clone()
                    .unwrap_or_else(|| p.remote_host.clone());
                had_legacy_baseline.push((p.id.clone(), host));
            }
            // A prediction mirroring `project_config.rs::is_all_empty`: seeding itself runs only from JS.
            let local_dir = PathBuf::from(&p.local_path);
            let already_owned = local_dir.join(".akidevsync").join("project.json").exists();
            if local_dir.is_dir() && !already_owned {
                let seed_file = crate::project_config::ProjectConfigFile {
                    name: p.name.clone(),
                    production_url: p.production_url.clone().unwrap_or_default(),
                    pull_excludes: p.pull_excludes.clone(),
                    push_excludes: p.push_excludes.clone(),
                    commands: crate::project_config::ProjectConfigCommands {
                        dev: p.dev_cmd_override.clone().unwrap_or_default(),
                        build: p.build_cmd_override.clone().unwrap_or_default(),
                        deploy: String::new(),
                        extra: Default::default(),
                    },
                    extra: Default::default(),
                };
                if !crate::project_config::is_all_empty(&seed_file) {
                    predicted_seed += 1;
                }
            }
        }
        let legacy_baseline_files = had_legacy_baseline.len();

        println!(
            "--- rehearsal: pre-migration counts (source of truth: {}) ---",
            projects_json_path.display()
        );
        println!("projects total: {}", backup_total);
        for (host, n) in &per_host {
            println!("  remote_host={}: {}", host, n);
        }
        println!("  remote_host=<empty>: {}", empty_host);
        println!("legacy flat baseline files: {}", legacy_baseline_files);
        println!(
            "predicted project.json seed count (reachable folder, no existing project.json, ≥1 non-empty legacy field): {}",
            predicted_seed
        );

        let changed_first = migrate_settings_and_state(&mut projects);
        println!("first run changed: {}", changed_first);

        // Persist and re-read from disk, as the boot path does; an in-memory count proves nothing about what landed.
        let projects_json_first =
            serde_json::to_string_pretty(&projects).expect("serialize migrated projects");
        std::fs::write(&projects_json_path, &projects_json_first)
            .expect("write migrated projects.json");
        let reread_raw =
            std::fs::read_to_string(&projects_json_path).expect("re-read projects.json");
        let reread: Vec<SyncProject> =
            serde_json::from_str(&reread_raw).expect("re-read projects.json must still parse");
        assert_eq!(
            reread.len(),
            backup_total,
            "projects.json re-read from disk after migration must still list every project the backup had ({})",
            backup_total
        );

        let mut with_state_dir = 0u32;
        for (id, host) in &had_legacy_baseline {
            assert!(
                !host.trim().is_empty(),
                "project {} had a legacy baseline but resolved to an empty host - migration cannot place it",
                id
            );
            let b = read_baseline(id, host);
            assert!(
                b.is_some(),
                "project {} host {} should have a per-host baseline.json after migration",
                id,
                host
            );
            assert!(pair_dir(id, host).unwrap().is_dir());
            with_state_dir += 1;
        }
        println!("post-migration: {} state/<id>/<host>/ dirs created from a legacy baseline (matches count above)", with_state_dir);
        assert_eq!(with_state_dir as usize, legacy_baseline_files);

        let snapshot_state_files = |root: &PathBuf| -> Vec<(PathBuf, String)> {
            let state_dir = root.join("state");
            let mut out = Vec::new();
            if let Ok(walker) = std::fs::read_dir(&state_dir) {
                for id_entry in walker.flatten() {
                    if let Ok(host_walker) = std::fs::read_dir(id_entry.path()) {
                        for host_entry in host_walker.flatten() {
                            if let Ok(file_walker) = std::fs::read_dir(host_entry.path()) {
                                for f in file_walker.flatten() {
                                    let content =
                                        std::fs::read_to_string(f.path()).unwrap_or_default();
                                    out.push((f.path(), content));
                                }
                            }
                        }
                    }
                }
            }
            out
        };
        let after_first = snapshot_state_files(&root);

        // The second run reloads from disk too, so idempotence covers the disk round trip.
        let mut projects_second: Vec<SyncProject> = serde_json::from_str(&reread_raw)
            .expect("second-run parse of the re-read projects.json");
        let changed_second = migrate_settings_and_state(&mut projects_second);
        assert!(!changed_second, "a second run against already-migrated data must be a no-op (release.B5 rehearsal must prove idempotency, not just assume it)");
        let projects_json_second =
            serde_json::to_string_pretty(&projects_second).expect("serialize second-run projects");
        std::fs::write(&projects_json_path, &projects_json_second)
            .expect("write second-run projects.json");
        let after_second = snapshot_state_files(&root);
        assert_eq!(
            after_first, after_second,
            "second run must leave every state file byte-identical to the first run's output"
        );
        assert_eq!(
            projects_json_second, projects_json_first,
            "second run must leave projects.json byte-identical to the first run's output"
        );
        println!(
            "second run changed: {} (expected false) - {} state files byte-compared identical",
            changed_second,
            after_second.len()
        );

        println!("--- rehearsal PASSED: {} projects (re-read from disk matches backup), {} per-host counts, {} legacy baselines migrated into {} state dirs, predicted {} project.json seeds, idempotent on re-run ---", backup_total, per_host.len(), legacy_baseline_files, with_state_dir, predicted_seed);
    }
}

//! Per-project tasks & notes, stored **inside the project's own working directory**.
//!
//! THE DECISION THIS FILE IMPLEMENTS (docs/plan/done/1.22.0-notes-json-ssot.md §1): the local repo is the single source of truth for a project. Tasks/notes used to live in central projects.json (local to one Mac, unversioned with repo); they now live at <local_path>/.akidevsync/notes.json meant to be committed.
//!
//! Everything about that file — path, shape, atomic write, lock — is owned here. sync.rs spells .akidevsync/ once more in the rsync protect filter to prevent mirroring deletion.
//!
//! WHY READ RETURNS TAGGED STATUS (NOT DEFAULTED STRUCT): unlike app-data files where unwrap_or_default() is safe, this file lives in git repos on potentially unmounted volumes. Collapsing unreadable files into empty causes UI to overwrite real user notes. Missing vs unreadable are distinct states, and only missing is writable.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Written into every file for provenance: bare URL identifying aki-dev-sync without prose.
const ABOUT_URL: &str = "https://github.com/lacvietanh/aki-dev-sync";

/// Reserved for future schema changes (read/written, no branching yet: files with higher schema still load normally).
const SCHEMA_VERSION: u32 = 1;

/// On-disk shape: serde(default) on every field lets forward-compatible or hand-trimmed files load without migration.
/// tasks is opaque JSON Value (schema/migrations owned by frontend src/utils/tasks.js); Rust reads only each task's `id`, the key `merge_task_patch` merges on.
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct ProjectNotesFile {
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub schema: u32,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub tasks: Vec<serde_json::Value>,
    /// Timestamp (epoch ms) stamped by Rust at write time.
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ProjectNotesStatus {
    /// File read and parsed. Writable.
    Ok,
    /// local_path is readable directory but notes file is missing (fresh clone/new project). Writable (creates dir + file).
    Missing,
    /// local_path is not a directory (unmounted volume/perms) or unreadable file. Not writable.
    Unavailable,
    /// File exists but contains invalid JSON (e.g. git merge conflict markers). Not writable and never defaulted to empty.
    Corrupt,
}

#[derive(Serialize, Clone, Debug)]
pub struct ProjectNotesRead {
    pub status: ProjectNotesStatus,
    /// Some only when status == Ok: UI cannot read content from unwritable states.
    pub file: Option<ProjectNotesFile>,
    /// Error message for Unavailable/Corrupt surfaced in UI tooltip (e.g. line numbers of conflict markers).
    pub error: Option<String>,
}

impl ProjectNotesRead {
    fn ok(file: ProjectNotesFile) -> Self {
        Self {
            status: ProjectNotesStatus::Ok,
            file: Some(file),
            error: None,
        }
    }
    fn missing() -> Self {
        Self {
            status: ProjectNotesStatus::Missing,
            file: None,
            error: None,
        }
    }
    fn unavailable(e: impl std::fmt::Display) -> Self {
        Self {
            status: ProjectNotesStatus::Unavailable,
            file: None,
            error: Some(e.to_string()),
        }
    }
    fn corrupt(e: impl std::fmt::Display) -> Self {
        Self {
            status: ProjectNotesStatus::Corrupt,
            file: None,
            error: Some(e.to_string()),
        }
    }
}

/// One entry of the boot-time batch read.
#[derive(Deserialize, Clone, Debug)]
pub struct ProjectNotesTarget {
    pub id: String,
    pub local_path: String,
}

/// The ONE place `.akidevsync/notes.json` is spelled in the Rust tree.
fn notes_path(local_path: &str) -> PathBuf {
    Path::new(local_path).join(".akidevsync").join("notes.json")
}

/// Validates local_path segment against traversal/control chars (untrusted input from projects.json / paired companion).
fn check_path(local_path: &str) -> Result<(), String> {
    crate::projects::validate_path_segment("local_path", local_path)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Synchronous read: returns structured statuses rather than Err for missing/corrupt/unreachable states.
fn read_blocking(local_path: &str) -> ProjectNotesRead {
    if let Err(e) = check_path(local_path) {
        return ProjectNotesRead::unavailable(e);
    }
    let dir = Path::new(local_path);
    // Checked BEFORE the file: "the volume is not mounted" and "this project has no notes yet" look identical at the file level (both are a NotFound), and only the second one may be written to.
    if !dir.is_dir() {
        return ProjectNotesRead::unavailable(format!(
            "'{}' is not a readable directory right now",
            local_path
        ));
    }
    let path = notes_path(local_path);
    let raw = match std::fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return ProjectNotesRead::missing(),
        Err(e) => return ProjectNotesRead::unavailable(e),
    };
    match serde_json::from_str::<ProjectNotesFile>(&raw) {
        Ok(file) => ProjectNotesRead::ok(file),
        // NOT `unwrap_or_default()`. See the module doc comment: defaulting here means showing an empty note over a git-conflicted file and then saving that emptiness on top of it.
        Err(e) => ProjectNotesRead::corrupt(e),
    }
}

/// Reads one project's notes file.
/// Uses spawn_blocking because local_path can live on network/external mounts that stall in kernel metadata/read calls.
#[tauri::command]
pub async fn read_project_notes(local_path: String) -> Result<ProjectNotesRead, String> {
    tauri::async_runtime::spawn_blocking(move || read_blocking(&local_path))
        .await
        .map_err(|e| format!("read_project_notes task join error: {}", e))
}

/// Batch read for app boot: one IPC round-trip for all projects; failures on unmounted volumes are isolated per target.
#[tauri::command]
pub async fn read_project_notes_map(
    targets: Vec<ProjectNotesTarget>,
) -> Result<HashMap<String, ProjectNotesRead>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        targets
            .into_iter()
            .map(|t| (t.id, read_blocking(&t.local_path)))
            .collect()
    })
    .await
    .map_err(|e| format!("read_project_notes_map task join error: {}", e))
}

/// Last-modified time (epoch ns) of a file, 0 when it is missing or unreadable.
pub(crate) fn file_mtime_ns(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
}

/// Each target's notes-file mtime, polled by the host to notice a write from outside the app (docs/feat/project-task-list.md § Outside writers).
/// spawn_blocking for the same reason as the reads: `stat` on a stalled network mount blocks.
#[tauri::command]
pub async fn read_project_notes_mtimes(
    targets: Vec<ProjectNotesTarget>,
) -> Result<HashMap<String, u64>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        targets
            .into_iter()
            .map(|t| {
                let mtime = match check_path(&t.local_path) {
                    Ok(()) => file_mtime_ns(&notes_path(&t.local_path)),
                    Err(_) => 0,
                };
                (t.id, mtime)
            })
            .collect()
    })
    .await
    .map_err(|e| format!("read_project_notes_mtimes task join error: {}", e))
}

/// Read-modify-write of one patch, serialized via WRITE_LOCK: `None` notes leave the disk text alone and tasks change only through `merge_task_patch` (CLAUDE.md multi-entity guard).
/// Returns the file as written, which also carries every outside change the caller had not seen yet.
#[tauri::command]
pub async fn write_project_notes(
    local_path: String,
    notes: Option<String>,
    upsert: Option<Vec<serde_json::Value>>,
    remove: Option<Vec<String>>,
) -> Result<ProjectNotesFile, String> {
    static WRITE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = WRITE_LOCK.lock().await;

    tauri::async_runtime::spawn_blocking(move || {
        write_blocking(
            &local_path,
            notes,
            upsert.unwrap_or_default(),
            &remove.unwrap_or_default(),
        )
    })
    .await
    .map_err(|e| format!("write_project_notes task join error: {}", e))?
}

fn task_id(task: &serde_json::Value) -> Option<&str> {
    task.get("id")?.as_str()
}

/// The one merge rule for task patches, shared with global_note.rs and mirrored by `mergeTaskPatch` (src/utils/tasks.js): drop `remove` ids, shallow-merge each `upsert` by id or append it.
pub(crate) fn merge_task_patch(
    tasks: &mut Vec<serde_json::Value>,
    upsert: Vec<serde_json::Value>,
    remove: &[String],
) -> Result<(), String> {
    if upsert.iter().any(|t| task_id(t).is_none()) {
        return Err("every task in a save needs a string id".into());
    }
    tasks.retain(|t| task_id(t).map_or(true, |id| !remove.iter().any(|r| r == id)));
    for entry in upsert {
        let existing = task_id(&entry)
            .and_then(|id| tasks.iter().position(|t| task_id(t) == Some(id)));
        match existing {
            Some(i) => {
                if let (Some(target), serde_json::Value::Object(fields)) =
                    (tasks[i].as_object_mut(), entry)
                {
                    target.extend(fields);
                }
            }
            None => tasks.push(entry),
        }
    }
    Ok(())
}

/// Synchronous core of write: allows unit tests to execute shipped logic directly without tokio runtime dependency.
fn write_blocking(
    local_path: &str,
    notes: Option<String>,
    upsert: Vec<serde_json::Value>,
    remove: &[String],
) -> Result<ProjectNotesFile, String> {
    check_path(local_path)?;
    // Refuse if not dir: prevents creating folders in empty mount stubs where notes would vanish on volume remount.
    if !Path::new(local_path).is_dir() {
        return Err(format!(
            "'{}' is not a readable directory right now",
            local_path
        ));
    }

    let path = notes_path(local_path);
    let current = read_blocking(local_path);
    let mut file = match current.status {
        ProjectNotesStatus::Ok => current.file.unwrap_or_default(),
        ProjectNotesStatus::Missing => ProjectNotesFile::default(),
        // Writing over a file we could not parse would destroy whatever is in it — which, for the realistic cause (conflict markers), is BOTH sides of the user's edit.
        ProjectNotesStatus::Corrupt => {
            return Err(format!(
                "'{}' is not valid JSON — resolve it before saving ({})",
                path.display(),
                current.error.unwrap_or_default()
            ))
        }
        ProjectNotesStatus::Unavailable => {
            return Err(current
                .error
                .unwrap_or_else(|| format!("Cannot read '{}'", path.display())))
        }
    };

    merge_task_patch(&mut file.tasks, upsert, remove)?;
    if let Some(n) = notes {
        file.notes = n;
    }
    // Rewritten on every write, so a hand-deleted or hand-edited value self-heals.
    file.about = ABOUT_URL.to_string();
    file.schema = SCHEMA_VERSION;
    file.updated_at = now_ms();

    // Pretty-printed: this file is meant to be diffed in git, and a one-line JSON blob makes every edit a whole-file diff.
    let json = serde_json::to_string_pretty(&file)
        .map_err(|e| format!("Failed to serialize notes: {}", e))?;
    // Atomic (temp + rename): this is the user's own writing and, until they commit it, its only copy — a write torn by a crash or a full disk destroys it outright.
    crate::system::write_atomic(&path, &json)?;

    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Self-cleaning scratch directory helper (avoids external tempfile crate dependency).
    struct Scratch(PathBuf);
    impl Scratch {
        fn new(tag: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("aki-notes-test-{}-{}", tag, std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
        fn path(&self) -> String {
            self.0.to_string_lossy().to_string()
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write_raw(dir: &Scratch, body: &str) {
        let p = notes_path(&dir.path());
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    fn write_notes(local_path: &str, notes: &str) -> Result<ProjectNotesFile, String> {
        write_blocking(local_path, Some(notes.into()), vec![], &[])
    }

    fn titles(file: &ProjectNotesFile) -> Vec<(String, String)> {
        file.tasks
            .iter()
            .map(|t| (t["id"].as_str().unwrap().to_string(), t["title"].as_str().unwrap_or("").to_string()))
            .collect()
    }

    fn pair(id: &str, title: &str) -> (String, String) {
        (id.to_string(), title.to_string())
    }

    #[test]
    fn missing_dir_reads_unavailable_not_missing() {
        // Unmounted volume must never report Missing (which is writable), only Unavailable.
        let r = read_blocking("/definitely/not/a/real/mount/point");
        assert_eq!(r.status, ProjectNotesStatus::Unavailable);
        assert!(r.file.is_none());
        assert!(r.error.is_some());
    }

    #[test]
    fn missing_file_in_a_real_dir_reads_missing() {
        let d = Scratch::new("missing");
        let r = read_blocking(&d.path());
        assert_eq!(r.status, ProjectNotesStatus::Missing);
        assert!(r.file.is_none());
    }

    #[test]
    fn invalid_json_reads_corrupt_and_never_defaults() {
        let d = Scratch::new("corrupt");
        write_raw(&d, "<<<<<<< HEAD\n{\"notes\":\"mine\"}\n=======\n");
        let r = read_blocking(&d.path());
        assert_eq!(r.status, ProjectNotesStatus::Corrupt);
        // Asserts corrupt JSON is never defaulted to empty (which would cause destructive overwrite of conflict markers).
        assert!(r.file.is_none());
    }

    #[test]
    fn a_file_with_only_one_key_still_loads() {
        // Every field carries #[serde(default)], so a hand-trimmed file is valid, not corrupt.
        let d = Scratch::new("partial");
        write_raw(&d, r#"{"notes":"x"}"#);
        let r = read_blocking(&d.path());
        assert_eq!(r.status, ProjectNotesStatus::Ok);
        let f = r.file.unwrap();
        assert_eq!(f.notes, "x");
        assert!(f.tasks.is_empty());
    }

    #[test]
    fn write_preserves_the_field_it_was_not_given() {
        let d = Scratch::new("preserve");
        write_blocking(
            &d.path(),
            Some("hello".into()),
            vec![serde_json::json!({"id":"a"})],
            &[],
        )
        .unwrap();
        // A notes-only edit must leave `tasks` exactly as it was — `None` means "leave it alone", never "clear it".
        let w = write_notes(&d.path(), "changed").unwrap();
        assert_eq!(w.notes, "changed");
        assert_eq!(w.tasks.len(), 1);
        // …and the reverse.
        let w = write_blocking(&d.path(), None, vec![], &["a".to_string()]).unwrap();
        assert_eq!(w.notes, "changed");
        assert!(w.tasks.is_empty());
    }

    #[test]
    fn a_task_edit_changes_only_that_task_and_keeps_tasks_another_writer_added() {
        let d = Scratch::new("entity");
        // The app last read [a, b]; meanwhile the notes skill (or a push from another machine) appended c and retitled b, and the app's patch names only a.
        write_raw(
            &d,
            r#"{"notes":"n","tasks":[{"id":"a","title":"A","pin":true},{"id":"b","title":"B from outside"},{"id":"c","title":"C"}]}"#,
        );
        let w = write_blocking(
            &d.path(),
            None,
            vec![serde_json::json!({"id":"a","title":"A edited"})],
            &[],
        )
        .unwrap();
        assert_eq!(
            titles(&w),
            vec![pair("a", "A edited"), pair("b", "B from outside"), pair("c", "C")]
        );
        assert_eq!(w.tasks[0]["pin"], true, "keys the patch did not carry stay as they were");
        assert_eq!(w.notes, "n");
    }

    #[test]
    fn remove_drops_only_the_named_task_and_upsert_appends_a_new_id() {
        let d = Scratch::new("remove");
        write_raw(
            &d,
            r#"{"tasks":[{"id":"a","title":"A"},{"id":"b","title":"B"},{"id":"c","title":"C"}]}"#,
        );
        let w = write_blocking(
            &d.path(),
            None,
            vec![serde_json::json!({"id":"d","title":"D"})],
            &["b".to_string()],
        )
        .unwrap();
        assert_eq!(
            titles(&w),
            vec![pair("a", "A"), pair("c", "C"), pair("d", "D")]
        );
    }

    #[test]
    fn a_task_without_a_string_id_is_refused_and_the_file_is_untouched() {
        let d = Scratch::new("noid");
        let body = r#"{"tasks":[{"id":"a","title":"A"}]}"#;
        write_raw(&d, body);
        assert!(write_blocking(&d.path(), None, vec![serde_json::json!({"title":"no id"})], &[]).is_err());
        assert_eq!(fs::read_to_string(notes_path(&d.path())).unwrap(), body);
    }

    #[test]
    fn write_rewrites_about_and_schema_even_if_hand_deleted() {
        let d = Scratch::new("about");
        write_raw(&d, r#"{"notes":"kept","tasks":[]}"#);
        let w = write_notes(&d.path(), "kept").unwrap();
        assert_eq!(w.about, ABOUT_URL);
        assert_eq!(w.schema, SCHEMA_VERSION);
        assert!(w.updated_at > 0);
    }

    #[test]
    fn write_refuses_a_corrupt_file_instead_of_overwriting_it() {
        let d = Scratch::new("refuse");
        let body = "<<<<<<< HEAD\n{}\n";
        write_raw(&d, body);
        assert!(write_notes(&d.path(), "new").is_err());
        // The bytes must be untouched: for the realistic cause (conflict markers) an overwrite destroys BOTH sides of the user's edit.
        assert_eq!(fs::read_to_string(notes_path(&d.path())).unwrap(), body);
    }

    #[test]
    fn write_refuses_a_directory_that_is_not_there() {
        // Creating it would materialise the notes inside an empty mount stub, where they vanish the moment the real volume comes back.
        assert!(write_notes("/definitely/not/a/real/mount/point", "x").is_err());
    }

    #[test]
    fn traversal_in_local_path_is_refused_on_both_paths() {
        assert_eq!(
            read_blocking("/tmp/../etc").status,
            ProjectNotesStatus::Unavailable
        );
        assert!(write_notes("/tmp/../etc", "x").is_err());
    }
}

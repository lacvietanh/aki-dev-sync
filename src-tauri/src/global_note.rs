use std::path::{Path, PathBuf};

/// On-disk shape: `#[serde(default)]` backfills empty tasks for legacy single-content files without migrations.
/// Tasks is opaque (`serde_json::Value`), owned by src/utils/tasks.js; Rust reads only each task's `id` (`project_notes::merge_task_patch`).
#[derive(serde::Serialize, serde::Deserialize, Default)]
pub struct GlobalNoteFile {
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub tasks: Vec<serde_json::Value>,
}

fn note_path() -> Result<PathBuf, String> {
    Ok(crate::app_paths::app_data_dir()?.join("globalnote.json"))
}

/// A missing file is an empty note; one that does not parse (corrupt, or caught mid-write by an outside writer) is an error, so the app keeps what it shows and never saves a blank over it.
fn read_note_at(path: &Path) -> Result<GlobalNoteFile, String> {
    if !path.exists() {
        return Ok(GlobalNoteFile::default());
    }
    let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&raw).map_err(|e| {
        format!("'{}' is not valid JSON — fix it before saving ({})", path.display(), e)
    })
}

/// Read-modify-write of one patch: `None` content leaves the disk text alone and tasks change only through `merge_task_patch` (CLAUDE.md multi-entity guard). Returns the file as written.
fn write_note_at(
    path: &Path,
    content: Option<String>,
    upsert: Vec<serde_json::Value>,
    remove: &[String],
) -> Result<GlobalNoteFile, String> {
    let mut current = read_note_at(path)?;

    crate::project_notes::merge_task_patch(&mut current.tasks, upsert, remove)?;
    if let Some(c) = content {
        current.content = c;
    }

    let json = serde_json::to_string(&current).map_err(|e| e.to_string())?;
    // Atomic (temp + rename): the note is the user's own writing and this is its only copy, so a write torn by a crash or a full disk destroys it outright.
    crate::system::write_atomic(path, &json)?;
    Ok(current)
}

#[tauri::command]
pub async fn read_global_note(_app: tauri::AppHandle) -> Result<GlobalNoteFile, String> {
    read_note_at(&note_path()?)
}

/// The note file's mtime (epoch ns, 0 when absent), polled by the host to notice a write from outside the app (docs/feat/project-task-list.md § Outside writers).
#[tauri::command]
pub async fn read_global_note_mtime() -> Result<u64, String> {
    Ok(crate::project_notes::file_mtime_ns(&note_path()?))
}

/// Serialized by `WRITE_LOCK` (async mutex) to prevent concurrent host/companion lost updates across `.await` points.
#[tauri::command]
pub async fn write_global_note(
    _app: tauri::AppHandle,
    content: Option<String>,
    upsert: Option<Vec<serde_json::Value>>,
    remove: Option<Vec<String>>,
) -> Result<GlobalNoteFile, String> {
    static WRITE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = WRITE_LOCK.lock().await;
    write_note_at(
        &note_path()?,
        content,
        upsert.unwrap_or_default(),
        &remove.unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Self-cleaning scratch directory, the same pattern as the project_notes.rs tests.
    struct Scratch(PathBuf);
    impl Scratch {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("aki-globalnote-test-{}-{}", tag, std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_note_file_that_does_not_parse_is_an_error_on_read_and_is_never_written_over() {
        let dir = Scratch::new("corrupt");
        let path = dir.0.join("globalnote.json");
        let half_written = r#"{"content":"my note","tasks":[{"id":"t1""#;
        fs::write(&path, half_written).unwrap();

        assert!(read_note_at(&path).is_err());
        assert!(write_note_at(&path, Some(String::new()), vec![], &[]).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), half_written);
    }
}

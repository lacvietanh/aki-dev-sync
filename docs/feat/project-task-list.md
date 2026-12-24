# Task List & Notes — shared engine, two data sources

> updated 2026-12-24 · v1.40.0

A lightweight task list and note-taking module, available in two places that now share one engine: **per-project** (the `TASKS` column, right before `GIT`) and **Global Note** (the titlebar sticky-note icon). Same add/pin/wish/done/notes behavior in both — only what backs the data differs.

## Shared architecture

| Layer | File | Owns |
| :-- | :-- | :-- |
| Pure logic | `src/utils/tasks.js` | `normalizeTasks` (migrations, non-mutating), `sortTasks` (3-tier order), `countOpen`/`countPinned`/`summarize`, `makeTask`, `mergeTaskPatch` (the JS copy of Rust's merge rule, for the optimistic update). No Vue, no persistence. |
| Factory | `src/composables/useTaskCollection.js` | `useTaskCollection({ owner, read, apply })` — one task list + one notes field over *any* data source, showing the owner `owner()` names now. Typing goes through `edit(field, taskId, text)` into a draft that `flushDrafts` saves (§ Saving); `addTask`/`toggleProp`/`removeTask` each send one entity-scoped patch to `apply(owner, patch)` (§ Outside writers). `read(owner)` also answers `tasksKnown`: false while the list may be incomplete (a project file not read yet, or unreadable). `hideCompleted` is local per instance (transient UI, never persisted). |
| List UI | `src/components/tasks/TaskListPanel.vue` | The whole task list markup: summary bar, hide-completed toggle, add-row, transition-group ordering, per-row pin/wish/title/detail/time/check/copy/delete. Presentational — takes `tasks`/`summary`/`hideCompleted`/`newTitle` as props, emits `edit` per keystroke, `commit` on blur, `update:newTitle` for the add row. |
| Notes UI | `src/components/tasks/NotesField.vue` | The auto-growing notes textarea (`field-sizing: content`, capped at `40vh`, then it scrolls; Global Note's fixed two-row box keeps its own `60vh` drag limit). Controlled: emits `update:modelValue` per keystroke and `commit` on blur, holds no text of its own. |
| Badges | `src/components/tasks/TaskCountBadges.vue` | The two absolute-overlay count badges (pinned amber, open white) — shared by `TaskCell.vue` (project row) and `AppHeader.vue` (Global Note button). |

Two data sources plug into the same factory:

- **Project tasks** — `useProjectTaskCollection(projectRef)` in `src/composables/useProjectTasks.js`. Reads `projectNotesFor(id)` (`projectNotesStore.js`); persists through `applyTaskEdit(projectId, patch)`, which is id-scoped and host-resolved (only ever touches the one project it names).
- **Global tasks** — `useGlobalTaskCollection()` in `src/composables/useGlobalNote.js`. Reads the mirrored `globalTasks`/`noteContent` refs; persists through `applyGlobalNoteEdit(patch)` (`src/store/noteStore.js`), the same patch contract over `globalnote.json`.

**Why this matters for correctness (multi-entity regression guard, CLAUDE.md):** `useTaskCollection` never imports a store directly — it only ever sees the functions passed in — so a bug in the Global Note wiring cannot reach a project's tasks, and vice versa. Each `apply` function is its own scoped persist funnel, and every patch names the tasks it changes by id, so a save cannot touch another task either; there is no shared "clear everything" path.

## Reached by

- **Project**: clicking the Tasks button in the `TASKS` column opens `ProjectTasksModal.vue` — header + `NotesField` + `TaskListPanel`, wired to `useProjectTaskCollection`.
- **Global**: clicking the titlebar sticky-note icon opens `GlobalNoteModal.vue` — the existing big monospace notes textarea (same `NotesField`, with `:deep()` style overrides for its larger look) + `TaskListPanel`, wired to `useGlobalTaskCollection`. Its `:deep()` override also resets the textarea's sizing from `NotesField`'s base `field-sizing: content` (inert in WKWebView) to a fixed `min-height: 42px` (2 rows) + `max-height: 60vh` + `resize: vertical`, so the drag handle has an explicit baseline. Below 700px width the modal locally repeats the narrow-mode padding trim on its own `.note-body`/`.note-footer` (scope-override outranks `main.css`'s global rule — same pattern as ChangelogModal/ClaudeProfileModal/SshConfigModal/UpdateModal). The titlebar button itself shows `TaskCountBadges` for the global list's pinned/open counts.

## Behavior
- **Click to open**: Clicking the Tasks button opens a focused centered modal (`ProjectTasksModal.vue`).
- **Add**: Type in the top input and press Enter or click the `+ Add` button.
- **Controls & States**: Grouped together on the far left rail of each task row:
  - **Checkmark (Done)**: Toggles the task's completion status. Completed tasks are struck through, dimmed (`opacity: 0.45`), and grayed out. Marking a task as completed automatically unpins it (sets `pin` status to `false`).
  - **Pin (📌)**: Ghim task lên đầu (disabled when task is done). Displays as an amber thumbtack (`fa-solid fa-thumbtack`) when active.
  - **Wish (🕒)**: Trạng thái "để sau" (disabled when task is done). Displays as a blue clock (`fa-regular fa-clock`) when active.
  - Inactive states are shown as faint icons (`opacity: 0.35`) without a background.
- **Copy Task Text**: A clipboard icon next to the delete button copies the task's title and description to the clipboard.
  - Format: `[Title]\n[Detail]` (or just `[Title]` if no detail is present).
  - Feedback: The copy icon temporarily switches to a green checkmark (`fa-check`) for 1.5 seconds to acknowledge successful copying.
- **Ordering & Transitions**:
  - Active Pinned tasks first $\to$ Active Normal tasks $\to$ Active Wish tasks $\to$ Completed tasks at the bottom.
  - Within each group, tasks are sorted stably by `created_at` (insertion order) to prevent jumping around.
  - Reordering uses Vue `<transition-group>` and native CSS `transform` transitions to slide rows smoothly.
- **Pin / Wish keep the task in view**: the toggle re-sorts the row (pinned first); the list then scrolls to it and the field of that row focused within the last 2 s (its title otherwise) takes focus again, so a just-opened task does not vanish from under the user.
- **Height**: both dialogs carry `.notes-dialog` (`main.css`): the dialog body is a flex column, so notes, add-row and the task list share the height the window leaves (the dialog stays capped at `90vh`), and the list is the scroller. A list of three or more tasks keeps a 120px floor and one or two tasks are never squeezed, so a long notes field in a short window scrolls the dialog body instead of crushing the list, and a short list leaves the dialog as short as its content. The box is anchored at the top edge a `--dialog-max-h` (`90vh`) dialog has, so it only grows downward.
- **Detail preview**: a collapsed detail shows at most three lines plus a half line that fades out (a `max-height` of 3.5 lines and a mask), so a fourth line is visibly cut and a three-line detail looks untouched. One detail is open at a time (`openDetailId` in `TaskListPanel.vue`): a click on a detail, or a key release inside it, opens it in full and closes the previous one; a click anywhere else in the panel closes it. Opening scrolls the list so the clicked row keeps its place (a detail above it just closed), then just far enough to show the end of the opened row, never past the row's own top. Rows below slide for the 0.3 s row-move transition, so the clicked row can be drawn up to about 5px off for that moment; its layout position holds unless the list is at either end of its scroll range: at the top there is nothing left to scroll back, so closing a detail above moves the row up, and at the end the browser pulls it down. Focus and blur never open or close it (they fire on mousedown, the rows below would move, and the click on a button there would be lost). The detail of a done task, and every detail while the notes file could not be read, is `readonly` rather than `disabled` so it opens the same way and stays selectable; an open done task drops its dimming. A blur caused by pressing a mouse button never changes what is under the pointer: the trim of a typed detail or note (§ Project Notes, Auto-trim) waits for the release, while what was typed is saved at once.
- **Fast Completion**: Pressing the Enter key while focused on a task's Title input instantly toggles its `done` status.
- **Hide Completed**: A checkbox in the header allows hiding finished tasks. When toggled, completed items vanish instantly (`display: none` to avoid layout glitches) while the remaining items slide up smoothly.
- **Badge Indicator**: The Tasks button on the project row displays a badge counting active tasks (todo + wish). The button and badge turn amber if any active task is pinned.

---

## Project Notes

In addition to individual tasks, a general **Project Notes** card is placed at the top of the task window. This notes card acts as a fast, zero-context-switching scratchpad for credentials, staging URLs, deploy commands, or other specific project configurations.

- **Auto-save**: saved while typing, like every other field (§ Saving).
- **Auto-trim**: Leading and trailing whitespaces and empty newlines are cleaned with `.trim()` on blur, for notes and task details the user typed in since the last blur (titles are not trimmed). A blur on a field nobody typed in writes nothing, so text another writer left with trailing whitespace is not rewritten.
- **Native Autogrow Height**: Replaced heavy JS keypress height listeners with CSS native **`field-sizing: content;`** on both the project notes and task detail textareas. Textareas resize instantly and smoothly on macOS WebKit (Tauri) without scrollbars or layout shifts; the notes textarea stops growing at `40vh` (Global Note's fixed box: `60vh`) and scrolls inside itself.

---

## Saving

Nothing typed lives only in an input: every edit path — click outside, Esc, Close, switching project, a store refresh, hiding the window — keeps it. Root cause of the Global Note loss this replaced and the design record: `docs/research/notes-realtime-save-llm-api.md`.

- **Drafts.** Each keystroke in a title, detail or notes field goes to a draft in `useTaskCollection.js`: one module-level map keyed by owner (`global` or a project id), field and task id. The field renders the draft, so nothing that replaces the store can reset what is on screen, and a closed dialog or another project's dialog keeps it.
- **When it is written.** Within 400 ms of the first unsaved keystroke (`SAVE_DELAY_MS`, a fixed delay, not reset by further typing), at once on blur, on Close/Esc (`closeGlobalNote`, `closeTasksModal` call `flushDrafts`), and when the window closes (`App.vue` holds the close in `onCloseRequested` until `flushDrafts` settles, at most `CLOSE_FLUSH_MS` 2 s; needs `core:window:allow-destroy`). A draft ends when the store holds its text — the host's optimistic update right after the flush, the mirror on a companion — or when a read with `tasksKnown` no longer holds its task (deleted from outside; nothing is left to save it into, and `Saving...` clears).
- **A failed write keeps the text** on screen (store or draft) and raises a Toast; the next keystroke or Close retries.
- **Residual:** Cmd+Q and Dock Quit do not wait: macOS ends the app through `applicationWillTerminate`, which tao 0.35.3 does not let anyone delay, so text typed in the last 400 ms before them is not written. The add-row text is kept per owner in memory only, until submitted.
- **Footer state (Global Note):** `Saving...` while a draft or a write is pending (`collection.unsaved`, `isGlobalNoteWriting()`), `Auto-saved` otherwise.

## Outside writers

`notes.json` has writers besides this app: the `akidevsync-notes` skill (`notes_cli.py`), AI agents editing the file, `git pull`, a push from another machine. `globalnote.json` has none today beyond this app and is treated the same way.

- **A save never erases their work.** Every write is one entity-scoped patch `{ notes?, upsert?, remove? }`. Rust re-reads the file under its lock and merges (`merge_task_patch`, `src-tauri/src/project_notes.rs`, shared by `global_note.rs`): `remove` drops tasks by id; each `upsert` entry shallow-merges only the keys it carries into the task with its `id`, or is appended. A task the app never saw, and every key a patch did not carry, stay as they are on disk. The same field written from two places is last-write-wins, with git as the recovery path. Tests: `project_notes.rs` `a_task_edit_changes_only_that_task_and_keeps_tasks_another_writer_added`, `remove_drops_only_the_named_task_and_upsert_appends_a_new_id`.
- **An open view picks up their work.** The host polls every 2 s (`NOTES_POLL_MS`, `App.vue`): `read_project_notes_mtimes` for every project and `read_global_note_mtime`, then re-reads only a file whose mtime changed (`pollProjectNotes`, `pollGlobalNote`). A read that changes nothing does not touch the store; a read that fails or does not parse (a half-written file) leaves the open view as it is, and the mtime is recorded only after a good read, so the next tick reads again. A field with a draft keeps showing it over the new content, the way an editor keeps an unsaved buffer; every other field shows the outside change. A missing or unreachable file reports mtime 0, so a remounted volume or a file the skill creates is picked up too.
- **No watcher dependency.** `notify` is not in the tree; a 2 s `stat` per project is a few syscalls, and both mtime commands are host-only (not in `COMPANION_ALLOWED_COMMANDS`).

---

## Data and persistence

### Project tasks & notes — `<local_path>/.akidevsync/notes.json` (since 1.22.0)

**The local repo is the source of truth for a project; a remote host is only somewhere its code runs.** Tasks and notes therefore live in the project's own working directory, not in the app's central `projects.json`. The file is meant to be committed — that is the point of the move. Design record: `docs/plan/done/1.22.0-notes-json-ssot.md`. Owner: `src-tauri/src/project_notes.rs` — the file's path, schema, and read/write logic; `sync.rs` also spells `.akidevsync/` once, in its rsync protect filter, and `projects.rs` carries a deprecation comment on the legacy fields (below).

**Self-hosting wrinkle, noted 2026-07-30, unresolved.** This app is itself a project the app can manage, so its own repo also grows a `.akidevsync/notes.json` — and this one is real: it holds the owner's actual task list for this project, not a fixture. It is gitignored in *this* repo rather than committed, which is the opposite of the paragraph above ("the file is meant to be committed — that is the point of the move"). That is a live tension, not a settled exception: "tasks travel with the repo so they're shareable" argues for committing it here of all places, while "this is the owner's private working list, not something to publish in an open-source repo" argues against. Left for the owner to decide; nothing here should be read as the resolution.

```json
{
  "about": "https://github.com/lacvietanh/aki-dev-sync",
  "schema": 1,
  "notes": "Staging URL, deploy notes…",
  "tasks": [ /* shape owned by src/utils/tasks.js — opaque to Rust */ ],
  "updated_at": 1753600000123
}
```

`about` and `schema` are rewritten on every write, so a hand-deleted value self-heals; `updated_at` is stamped by Rust on every write. Every field carries `#[serde(default)]`, so a file written by a future version — or hand-trimmed to `{"notes":"x"}` — still loads.

**The read returns a STATUS, not a defaulted struct.** `global_note.rs` needs no status: its file lives in app data, a corrupt one simply fails the read and the write. Here the file sits in a git repo the user also edits and pulls over, on a path that may be an unmounted external volume, so "could not read it" is ordinary and recoverable:

| `status` | Means | Writable? |
| :-- | :-- | :-- |
| `ok` | read and parsed | yes |
| `missing` | directory readable, no file yet (fresh clone, first note) | yes — the write creates it |
| `unavailable` | `local_path` is not a readable directory, or the file cannot be read | **no** |
| `corrupt` | present but not valid JSON (git conflict markers) | **no** |

Collapsing those four into "empty" is exactly the data-loss bug the type exists to prevent: the UI would show an empty note and then save that emptiness over the user's real one. `isProjectNotesWritable(id)` (`src/composables/useProjectNotes.js`) is the SINGLE predicate every read-only state in the UI reads — no component re-derives it. Not writable ⇒ `TaskCell` dims and drops its badges (never `0`, which would claim there are no tasks), the modal title gains the status as a suffix with the parse error in its tooltip, the notes field is `readonly` and the task controls are disabled — all on elements that already existed (Extreme Narrow).

**Writes are read-modify-write under one global async mutex**, then `write_atomic` (temp + rename), with the entity-scoped patch of § Outside writers: `None` notes mean *leave what is on disk alone*, never *clear it*, and tasks change only by id. An `upsert` entry without a string `id` is refused before anything is written. The write returns the file as written, which the store re-seeds from. No CRDT, no conflict UI — git is the recovery path.

**When the app re-reads the file.** App launch and the titlebar Refresh (`loadData`'s hydrate pass), each time the Tasks dialog opens (`requestProjectNotesRefresh`, watched on `showTasksModal`/`tasksProject` in `ProjectTasksModal.vue`), and whenever the 2 s poll sees its mtime change (§ Outside writers).

**A late read must never land on top of an edit.** The read is `spawn_blocking` precisely because it can stall for tens of seconds on an unhealthy network mount, so this sequence is reachable: modal opens → refresh starts → user edits → `applyTaskEdit` writes and re-seeds → *then* the pre-edit read resolves. Applying it would revert the edit on screen and persist that reverted content on the next save — the 1.20.0 bug in a new place. So `projectNotesStore.js` keeps a **per-id generation counter**: every edit and every read bumps it when it is asked for; a read drops its result, and a write skips re-seeding the entry from the file it wrote, once the counter has moved past its own token. The same counter is why a `local_path` change sets the entry to `'unknown'` **synchronously** before kicking off the re-read — until that read lands, the old directory's entry would otherwise still answer `ok`/writable while `applyTaskEdit` already writes to the new path.

Reads and writes of one project's file also share one **per-id queue** (`queueProjectNotesIo` in `projectNotesStore.js`; the queue and the counter come from `createKeyedIo`, `src/utils/keyedIo.js`, which `noteStore.js` uses too), so a read never lands between an edit's optimistic update and its write: a refresh queued after a write reads what that write put on disk, and a hydrate or poll batch waits out each id's queue before it reads. Rust's mutex makes the *file* safe; the queue and the counter keep the *store* from showing an older state than the one on screen.

**One writer, one funnel.** `applyTaskEdit` (`src/store/remoteActions.js`) is the only call site of `write_project_notes`, including the migration. PERSIST-1 is unchanged: it is still an `action()`, so a phone's edit is dispatched as an intent and the whole body runs on the Mac. **That is the entire companion story** — reads reach a phone through the mirrored `src/store/projectNotesStore.js` (every `isRef` export of `src/store/*.js` is auto-mirrored), so no command was added to `COMPANION_ALLOWED_COMMANDS`. The refused-write guard runs *before* the store is mutated, or the UI would show a change that never reached disk and the next `broadcastFull()` would silently revert it — the exact shape of the 1.20.0 "task note reverts" bug.

**Excludes.** Since 1.24.0, `.akidevsync/` is no longer excluded from either direction — the owner wants notes/metadata to travel with the project, and a one-time `migrateStripNotesExcludes` removes the entry from existing projects' lists. Residual risk, accepted: a project that was PULLed before it was ever PUSHed has no `.akidevsync/` on the remote yet, so a mirror PULL (`delete_on_pull` defaults to `true`, which passes `--delete`) removes the local one. That risk is now closed: whenever `build_rsync_args` (`src-tauri/src/sync.rs`) adds `--delete` for a mirror direction, it also adds `--filter=P .akidevsync/`, an rsync protect rule that stops `--delete` from ever removing the receiver's `.akidevsync/` while leaving normal transfer of it untouched.

**Migration off `projects.json`** runs once per launch in `loadData`, after hydration, in `migrateLegacyProjectNotes`. Flagless idempotence: a record with no `tasks`/`notes` key is by definition migrated, and Rust enforces the one-way property —

```rust
#[serde(default, skip_serializing_if = "Option::is_none")] pub tasks: Option<Vec<ProjectTask>>,
#[serde(default, skip_serializing_if = "Option::is_none")] pub notes: Option<String>,
```

so a cleared key is never re-materialized, not even by a stale companion array (the `sync_git` precedent). An on-disk file with content **wins** over the legacy fields; an `unavailable`/`corrupt` directory is skipped entirely and retried next launch. Both fields and `ProjectTask` were removed from `projects.rs` in 1.32.0 (`docs/plan/done/settings-and-state-layout.md` § C, F4) — the migration above had already made them permanently empty in practice, so the struct now matches what every project's data has looked like since 1.22.0.

**`.akidevsync/` is ordinary project data on the wire, including `project.json` (1.32.0).** Like `notes.json`, a mirror direction (`--delete` ON) lets the remote's copy of `.akidevsync/project.json` win exactly as it would for any other source file the receiver no longer has locally — the file is counted by the sync badges and protected from `--delete` erasure (above), not given a second, separate transfer path. See `docs/plan/done/settings-and-state-layout.md` § A for the by-design reasoning and `docs/research/akidevsync-project-config-scope-2.md` for `project.json`'s own field-placement decision.

### Global tasks — `~/.aki/devsync/globalnote.json`

Deliberately not moved: the Global Note is not project-scoped, so it has no repo to live in (`src-tauri/src/global_note.rs`).

```rust
pub struct GlobalNoteFile {
    #[serde(default)] pub content: String,
    #[serde(default)] pub tasks: Vec<serde_json::Value>,  // opaque to Rust except `id`
}
```

`tasks` is `serde_json::Value`, not a typed struct — Rust reads only each task's `id`, the merge key, for either data source; `src/utils/tasks.js` is the one owner of the task schema and its migrations. `write_global_note(content, upsert, remove)` takes the same patch and the same `merge_task_patch` as `write_project_notes`, returns the file as written, and refuses a file that does not parse instead of replacing it; `read_global_note` fails on such a file too, so the open note keeps what it shows and no blank is ever saved over it (test: `global_note.rs` `a_note_file_that_does_not_parse_is_an_error_on_read_and_is_never_written_over`). `noteStore.js` runs its writes and re-reads through the same `createKeyedIo` queue and generation counter as the project side. Timestamps are generated on the frontend via `Date.now()`.

---

## Key files

- `src/utils/tasks.js` - pure task functions (`normalizeTasks`, `sortTasks`, `summarize`, `makeTask`, `mergeTaskPatch`), shared by both data sources.
- `src/utils/keyedIo.js` - `createKeyedIo()`: the per-key I/O queue and generation counter both note stores use.
- `src/composables/useTaskCollection.js` - the factory (`useTaskCollection({ owner, read, apply })`), the shared drafts and `flushDrafts`. Test: `scripts/tests/task-drafts.test.mjs` (`node --test`).
- `src/components/tasks/TaskListPanel.vue`, `NotesField.vue`, `TaskCountBadges.vue` - shared presentational components.
- `src/composables/useProjectTasks.js` - `useProjectTaskCollection(projectRef)`, plus modal open/close state (`showTasksModal`, `tasksProject`).
- `src/composables/useGlobalNote.js` - `useGlobalTaskCollection()`, plus `initGlobalNote`/`openGlobalNote`/`closeGlobalNote`/`pollGlobalNote`.
- `src/store/noteStore.js` - `noteContent`, `globalTasks` (mirrored), `applyGlobalNoteEdit` (the patch persist funnel), `reloadGlobalNote`.
- `src-tauri/src/project_notes.rs` - the notes file: path, schema, tagged read status, locked read-modify-write, `merge_task_patch`, `read_project_notes` / `read_project_notes_map` / `read_project_notes_mtimes` / `write_project_notes`.
- `src/App.vue` - starts the 2 s outside-writer poll on the host and flushes drafts when the window closes.
- `src/store/projectNotesStore.js` - `projectNotes` (mirrored) + the three id-scoped accessors, the generation counter and `queueProjectNotesIo`; the companion read path.
- `src/composables/useProjectNotes.js` - hydrate/refresh/`pollProjectNotes`, `isProjectNotesWritable`, `projectNotesFor`, `migrateLegacyProjectNotes`.
- `src/store/remoteActions.js` - `applyTaskEdit` (the ONE writer) and `requestProjectNotesRefresh`; also `applyProjectConfig` (below).
- **The one-owner-per-file settings/state split (`project.json`, `projects.json`, `state/`, and this file's own `notes.json`) is documented in full in `docs/arch/settings-and-state.md`** — sole-owner modules (`project_config.rs`, `sync_state.rs`), read-through/write-through wiring, the boot-time migration order, and the deprecated-field table. This file only lists the source paths below; read the arch doc for how they fit together.
- `src-tauri/src/project_config.rs` (1.32.0) - `<local_path>/.akidevsync/project.json`, sole owner. `read_project_config` / `read_project_config_map` / `write_project_config` / `write_project_configs_if_missing` (the migration seed entry point).
- `src/store/projectConfigStore.js` - `projectConfigs` (mirrored) + the same id-scoped accessor/generation-counter shape as `projectNotesStore.js`.
- `src/composables/useProjectConfig.js` - besides the config-dialog/registry logic it already owned, also `hydrateProjectConfig`/`refreshProjectConfig` for `project.json`, `hydrateRemoteFromTargets`/`resolveHostSwitch` for `targets.<host>`, `hydrateLastSyncFromState` for sync outcomes, and `saveProjectsList`'s payload-stripping funnel. The save-permission check itself is `projectConfigPure.js::canSaveProjectConfig` (shared by the writer and the dialog's Save button).
- `src-tauri/src/sync_state.rs` (1.32.0) - `~/.aki/devsync/state/<id>/<host>/{baseline.json,last_sync.json}`, sole owner. `read_baseline`/`write_baseline`, `write_last_sync`/`read_last_sync_all`, `delete_project_state`, and the boot-time migration.
- `src-tauri/src/projects.rs` - the DEPRECATED `notes`/`tasks` `Option<serde_json::Value>` fields on `SyncProject` (the typed `ProjectTask` struct itself is gone); removal timing tracked in `docs/arch/settings-and-state.md`'s deprecated-field table, not a separate plan doc.
- `src-tauri/src/global_note.rs` - `GlobalNoteFile`, `read_global_note`/`read_global_note_mtime`/`write_global_note` commands.
- `src/components/TaskCell.vue` - project row's trigger button, using `TaskCountBadges`.
- `src/components/modals/ProjectTasksModal.vue`, `GlobalNoteModal.vue` - the two modals, each just header/footer + `NotesField` + `TaskListPanel`.
- `src/components/ProjectTable.vue` - `TASKS` column placement and layout.
- `src/components/AppHeader.vue` - Global Note button, with `TaskCountBadges` for pinned/open counts.
- `src/composables/useProjectConfig.js` - new-project defaults, `migrateStripNotesExcludes`, and the hydrate + migrate sequence inside `loadData`.

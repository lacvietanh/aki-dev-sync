# Notes and tasks: realtime save, outside writers, an API for an LLM

Status: amended 2026-12-12

## Start time

2026-12-12, ~18:20 UTC+7, on 1.38.0.

## Initial purpose

Owner note `task-1796685735492`: notes and tasks must save in real time; a Global Note was lost after an accidental click outside the dialog.

- (a) No edit path may drop typed text (click outside, close, Esc, switching, window hide, quit); find the exact path that lost the note and close it.
- (b) A save must never erase what another writer put in the file (the `akidevsync-notes` skill, an agent, `git pull`): writes scoped per entity, tested with at least two entities, and an open view picks up outside changes the way an editor does, without discarding unsaved local text.
- (c) Research only: what API an AI/LLM should use on these files, the consistency rules every writer follows, and what carries over to aiobox.

Constraints: prefer no new dependency; a command that blocks follows CLAUDE.md "NEVER BLOCK THE UI"; every new command granted in capabilities if needed.

## Strategy

1. Trace every way the Global Note dialog closes against where typed text lived before 1.38.0's rework, line by line.
2. Trace the write path from keystroke to file for both data sources and find where a write replaces data it did not change.
3. Fix both at their single funnel (one draft store, one patch shape, one Rust merge) and verify the edge paths in a hidden dev instance.
4. Derive (c) from the same contract, checked against the one outside writer that exists today, `notes_cli.py`.

## Checklist

- [x] Read `BaseModal.vue`, `NotesField.vue`, `useGlobalNote.js`, `noteStore.js`, `global_note.rs`, `project_notes.rs`, `remoteActions.js`, `useProjectNotes.js`, `TaskListPanel.vue` (pre-rework).
- [x] Reimplemented the save path (§ R3) and added Rust tests with two and three tasks.
- [x] `cargo test`, `npm run build`, `npm run test:ui-audit`.
- [x] Runtime checks in a hidden dev instance (`npm run dev:agent` + `npm run ctl -- eval`, data dir `~/.aki/devsync-dev`).
- [x] Read `notes_cli.py` (the `akidevsync-notes` skill) for how it writes.
- [ ] aiobox's notes code: not read (§ R5).

## Result

**R1. How the Global Note was lost (pre-rework code).**

Typed text lived only in `NotesField`'s local value; it reached the store and the disk on the textarea's `change` event, which fires on blur (`NotesField.vue:11`, `handleChange` at `:46`). Any close that happens without a blur first drops it:

| Path | What happened | Certainty |
|---|---|---|
| Esc | `BaseModal.vue:60` listens on `window` keydown in the capture phase (`:68`) and emits close while the textarea is still focused. `closeGlobalNote` (`useGlobalNote.js:37`) flushed the old `noteContent`, the dialog unmounted, the text was gone. | Certain from code |
| Click outside after a drag | A text selection started in the textarea and released over the dark overlay produces a `click` on their common ancestor, the overlay, so `@click.self` closes (`BaseModal.vue:3`, `:64`) with no blur. | The close-without-blur is certain from code; that WebKit targets the common ancestor is assumed, not observed |
| Plain click outside | `mousedown` on the overlay blurs the textarea first, so `change` fires and the text is saved. | Not a loss path |
| Typing during a save | `flushSave` returned the save already in flight (`useGlobalNote.js:51`), so text typed while it ran was not written by that call; closing then dropped it. | Certain from code |

Which of the first two the owner hit is not knowable from here; both are closed.

**R2. How a save erased other writers' work (pre-rework code).**

- Every task edit sent the whole `tasks` array (`project_notes.rs:177`, `write_global_note`), so a task another writer added or changed after the app's last read was overwritten. The `clobbered` toast (`project_notes.rs:226`) reported it after the fact and could not undo it.
- `write_global_note` read a corrupt file as empty (`global_note.rs:43`, `unwrap_or_default`) and then wrote over it.
- An open dialog re-read the file only on open, Refresh or launch, so it kept showing, and then saving over, an old copy.

**R3. The design that replaced it** (current-state description: `docs/feat/project-task-list.md` § Saving, § Outside writers).

| Concern | Mechanism |
|---|---|
| Text never lives only in an input | Every field renders a draft (module-level map keyed by owner, field, task id); the store or a dialog unmount cannot reset it |
| Real-time save | Draft written 400 ms after the first unsaved keystroke, on blur, and on Close/Esc (`flushDrafts`) |
| Entity-scoped write | Patch `{ notes?, upsert: [{id, …changed keys}], remove: [id] }`, merged under Rust's lock into the file as it is on disk (`merge_task_patch`) |
| Outside changes appear | Host polls file mtimes every 2 s and re-reads only a changed file; a field with a draft keeps showing the draft |
| A late read or older write never lands over newer text | Per-id generation counter plus one queue shared by reads and writes, on both data sources |
| Corrupt global file | Refused on write, never replaced |

**R4. (c) An API for an AI/LLM, and the rules every writer follows.**

The file is the API. The app is one writer among several, so the contract has to hold for a process that knows nothing about the app:

1. **Patch by id, never write a stale whole array.** Re-read the file immediately before writing and change only the tasks and keys you mean to change. The app does exactly this under its lock.
2. **Write atomically**: a temp file in the same directory, then rename. The app's poll may read at any moment; a half-written file reads as `corrupt` and turns the dialog read-only until the next poll.
3. **Ids are strings, unique, never reused**: `task-<epoch ms>`, bumped by one on a collision. A patch entry without a string id is refused by the app.
4. **Stamp `updated_at`** (epoch ms) on every task you change and on the file.
5. **Never replace a file you cannot parse.** Stop and report; the user fixes it (often git conflict markers).
6. **Same field, two writers: last write wins**, with git as the recovery path. No locking across processes and no conflict UI; the window is the time between a writer's read and its rename.
7. **No signal needed**: the app shows an outside change within 2 s, and an unsaved draft in the app is kept on screen and written over that field when it is saved.

Operations an LLM needs, all expressible as one patch: list (read), add (`upsert` with a new id and every field), update (`upsert` with the id and the changed keys), toggle done/pin/wish (same), delete (`remove`), set notes (`notes`).

`notes_cli.py` (the `akidevsync-notes` skill, read on this box at `~/.agents/skills/akidevsync-notes/scripts/notes_cli.py`) follows rules 3 and 4 but not 1 or 2: it loads the whole file, edits it, and rewrites it in place with `open("w")` (`save`, line 37). An app edit landing between its load and its write is overwritten, and a poll landing mid-write sees a truncated file. Both windows are milliseconds wide; the skill's source is outside this repo.

An API hosted by the app (commands over the control socket or the companion relay) was considered and rejected: it only works while the app runs, and it would be a second contract beside the file, which agents and `git` touch anyway.

**R5. What carries over to aiobox.** Not checked against aiobox's code. What transfers as a pattern, independent of its data model: render fields from a draft that a store refresh cannot overwrite; flush drafts on a timer, on blur and on every close path, Esc included; write entity-scoped patches merged at the single writer; poll the mtime instead of adding a watcher crate; guard reads and writes with a per-entity generation counter and queue.

**Verification.**

- `cargo test --manifest-path src-tauri/Cargo.toml project_notes`: 12 passed. New: `a_task_edit_changes_only_that_task_and_keeps_tasks_another_writer_added` (three tasks: an outside writer pinned one, retitled another and added a third; the app's patch for the first keeps all three), `remove_drops_only_the_named_task_and_upsert_appends_a_new_id`, `a_task_without_a_string_id_is_refused_and_the_file_is_untouched`. Not observed: the new tests failing against the old whole-array write (the red run was not made).
- Hidden dev instance, new code: text typed with the field still focused, then Esc, was on disk and shown on reopen; text typed, then a click dispatched on the overlay with the field still focused, was on disk; a title typed without blur was written within the delay; an outside write adding a task and changing another task's detail appeared in the open dialog without moving focus; the app's next save kept both.
- Not observed at runtime: a draft surviving an outside change of the same field (the 400 ms save usually lands first), the companion path, quitting within 400 ms of typing.

**Corroborating links:** `docs/feat/project-task-list.md` § Saving, § Outside writers; `docs/research/notes-vietnamese-ime.md` R4 (the same draft fix closes a focused-field reset).

## Decision

**Action** — code: `src/composables/useTaskCollection.js`, `src/components/tasks/TaskListPanel.vue`, `src/components/tasks/NotesField.vue`, `src/components/modals/GlobalNoteModal.vue`, `src/components/modals/ProjectTasksModal.vue`, `src/composables/useGlobalNote.js`, `src/composables/useProjectTasks.js`, `src/composables/useProjectNotes.js`, `src/store/noteStore.js`, `src/store/projectNotesStore.js`, `src/store/remoteActions.js`, `src/App.vue`, `src-tauri/src/project_notes.rs`, `src-tauri/src/global_note.rs`, `src-tauri/src/lib.rs`. Docs: `docs/feat/project-task-list.md`, `docs/arch/settings-and-state.md` (row 1).

Decided, with what was rejected:

- **Save 400 ms after the first unsaved keystroke, plus on blur and close** · the owner asked for real time, and the input handler only touches the draft · rejected: save on blur only (the path that lost the note), save on every keystroke (one disk write per key).
- **Poll mtimes every 2 s** · no new dependency, a few `stat` calls per tick, host only · rejected: the `notify` crate (new dependency, platform watcher quirks on network volumes).
- **Last write wins per field, no conflict UI** · the merge already keeps every other task and key; the remaining same-field race is rare and git recovers it · rejected: the `clobbered` toast (it warned after the data was gone).
- **A draft for a task deleted elsewhere is not saved** · re-creating it would bring back a task with only one field · it stays on screen until the dialog closes.
- **No app-hosted API for agents** · § R4.

**Follow-up (outside this repo):** `notes_cli.py` should re-read just before writing and write through a temp file and rename (R4 rules 1 and 2).

**Cross-references:** `docs/feat/remote-control.md` (the Global Note row of the shared-state list, updated to the patch save).

## Amendments

- 2026-12-12 · § Decision (draft for a deleted task): the draft is dropped once a read that can be trusted (`tasksKnown`) no longer holds the task, so the footer stops reading `Saving...`; it no longer stays until the dialog closes.
- 2026-12-12 · § R3 (corrupt global file): `read_global_note` now fails on it as well, so the open note keeps what it shows instead of showing a blank; the poll retries the read on the next tick.
- 2026-12-12 · § Initial purpose (a), quit: closing the window now waits up to 2 s for pending text (`App.vue` `onCloseRequested`). Cmd+Q and Dock Quit still drop text typed in the last 400 ms: macOS ends the app through `applicationWillTerminate`, which tao 0.35.3 handles with no event the app can delay (`tao-0.35.3/src/platform_impl/macos/app_delegate.rs:131`).

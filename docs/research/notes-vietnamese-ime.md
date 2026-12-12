# Vietnamese typing fails in the Notes/Tasks dialogs but not in aiobox

Status: superseded by docs/research/notes-vietnamese-ime-2.md (R1 is wrong; R4 stands)

## Start time

2026-12-12, ~18:20 UTC+7, on 1.38.0.

## Initial purpose

Owner note `task-1797073742156`: Vietnamese typing (OpenKey) suddenly fails in the Notes/Tasks UI, while typing the same way in aiobox, another Tauri app, works. Find the cause only as far as evidence carries it, fix what the evidence supports, and give the owner one check that settles it. Constraint: the investigation runs from a remote box, so OpenKey's live state and the owner's keystrokes cannot be observed, only files and code.

## Strategy

1. Separate the two places a per-app difference can come from: the input method's per-app state, and this app's input code.
2. Read OpenKey's persisted state on the Mac and its source for what it does when the frontmost app changes.
3. Diff this app's input path across recent releases and compare its webview stack with aiobox's.

## Checklist

- [x] Read `~/Library/Preferences/com.tuyenmai.openkey.plist` (binary plist, decoded with `plistlib`).
- [x] Read OpenKey's `OnActiveAppChanged`, `switchLanguage` and `saveSmartSwitchKeyData` in its source.
- [x] `git log` of `TaskListPanel.vue`, `NotesField.vue` and the two modals since 1.35.0.
- [x] Checked notes typed in the app on Dec 6 and Dec 8 for diacritics.
- [x] Traced how a store replacement reaches a focused field (Vue `v-model` on the old title/detail inputs).
- [ ] Observe OpenKey's menu-bar mode with the app frontmost: owner-only (R3).

## Result

**R1. Leading cause: OpenKey Smart Switch remembers English for this app.**

| Evidence | Source |
|---|---|
| `UseSmartSwitchKey = 1`: per-app language memory is on | OpenKey plist, mtime 2026-12-12 18:16:35 +0700 |
| `smartSwitchKey` entries: `aki.devsync` = 0, `aki.aiobox` = 1, `app.aiobox.desktop` = 1 | same plist |
| `vLanguage == 0` is English mode; `OnActiveAppChanged` applies the remembered value whenever the frontmost app changes; switching language with the hotkey while an app is frontmost saves it for that app (`saveSmartSwitchKeyData`) | [OpenKey.mm](https://raw.githubusercontent.com/tuyenvm/OpenKey/master/Sources/OpenKey/macOS/ModernKey/OpenKey.mm), read 2026-12-12 |

So each time Aki Dev Sync comes to the front, OpenKey switches to English, and each time aiobox comes to the front it switches back to Vietnamese. That is exactly "broken here, fine in aiobox", with no code involved. How the app came to be remembered as English is not known; the likely way is switching to English inside the app once, for example to type in one of its terminals: Smart Switch is per app, not per field, so the terminals and the notes share one memory.

**R2. Ruled out: a code change in this app.**

- No change to the input path between 1.35.0 and 1.38.0; `TaskListPanel.vue` last changed in `8d0dc23`.
- aiobox runs the same stack (Tauri v2, wry/tao, WKWebView), so the webview cannot account for the difference.
- Notes dated Dec 6 and Dec 8 in this app's notes files carry full diacritics, so the same code accepted Vietnamese input days before the report.

**R3. Caveat.** The note itself contains `thư` and `tư`, so at least part of it was typed with Vietnamese on. Either the mode was toggled while writing it, or it was written somewhere else; this does not change R1 but means R1 is not proven until the owner check runs.

**R4. A separate code issue, real but not linked to this report.** Before 1.38.0's save rework, task titles and details were `v-model` bound to the task object in the store, and the project notes field copied the store into a local value. When the store was replaced while a field was focused (a write re-seeding the entry, a refresh landing), Vue wrote the stored value back into the field (`el.value`), which drops whatever was typed since the last save and would also cut an IME word in half. The rework renders every field from a draft that a store replacement cannot overwrite (`docs/feat/project-task-list.md` § Saving). No evidence ties this to the owner's report: it needs a store replacement during typing, and the report describes typing failing outright.

**Verification.** R1's three facts and R2 were read directly. Unverified: OpenKey's mode at the moment the owner typed, and whether R4 happened during the report. The owner check settles R1:

1. Bring Aki Dev Sync to the front and look at the OpenKey menu-bar icon: `E` means English.
2. Press the OpenKey switch key once inside the app (OpenKey now remembers Vietnamese for it).
3. Type `tiếng việt` into a task title. If it comes out right, R1 was the cause and nothing in the app needs to change.

**Corroborating links:** `docs/research/terminal-vietnamese-ime-root-cause-5.md` (the terminal's own IME chain, a different input path), `docs/feat/project-task-list.md` § Saving.

## Decision

- **No action in code for R1**: the cause is an input-method setting on the owner's Mac; the fix is the owner check's step 2.
- **Action for R4**: fixed as part of the realtime-save rework, `docs/research/notes-realtime-save-llm-api.md`, `docs/feat/project-task-list.md` § Saving.
- **Rejected: an IME-composition guard on the title's Enter key** (Enter toggles a task done): an input method that commits a composed word with Enter could toggle the task at the same time. No evidence links this to the report, so it stays a known edge, not a change.

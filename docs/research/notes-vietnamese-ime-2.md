# Vietnamese typing fails in the Notes/Tasks dialogs — OpenKey's corrections lost, not its mode

Status: amended 2026-12-13

Chain: follows `notes-vietnamese-ime.md`, whose R1 (OpenKey Smart Switch remembers English for this app) is wrong and whose Decision this doc replaces.

## Start time

2026-12-12, ~20:00 UTC+7. Installed app 1.38.0, process running since 2026-12-04 22:01; working tree carries the uncommitted 2026-12-12 sweep.

## Initial purpose

The owner rejected the predecessor's R1: switching OpenKey's mode is routine for them, and the half-accented, half-plain text in their notes is what the broken typing produced, in the note editor itself, not only in the in-app terminal. Find what the evidence supports. Constraints: run from the remote box through AkiMCP, so no keystroke can be observed; AkiMCP's command allowlist has no `ioreg` or `log show`; the result ships with `npm run build:app`, which restarts the app.

## Strategy

1. Read the reported note as a recording of OpenKey's output: which of its output shapes reached the field and which did not.
2. Re-read OpenKey 2.0.5 (the installed version): the tap callback, how it sends a correction, Smart Switch.
3. Bound the onset from owner-typed notes across every project, and list what changed on the Mac inside that window.
4. Compare this app with aiobox: text field, window setup, process age.

## Checklist

- [x] OpenKey 2.0.5 source: `OpenKeyCallback`, `SendBackspace`, `SendNewCharString`, `OnActiveAppChanged`, `OnInputMethodChanged`, `SmartSwitchKey.cpp`.
- [x] Tasks created since 2026-12-06 in all 29 projects' `.akidevsync/notes.json`: with or without diacritics, by creation time.
- [x] Start times of the app, its WebContent process, aiobox, OpenKey and Deskflow (`ps`).
- [x] `com.apple.HIToolbox.plist`: enabled, selected and recent input sources, last change time.
- [x] aiobox's note textarea (`desktop/src/components/profile/ProfileNotesModal.vue`) and `tauri.conf.json` against this app's.
- [x] App code between a key and the field, 1.38.0 and working tree: no handler acts on Backspace or on characters outside the terminal; terminal listeners are scoped to the terminal's own textarea.
- [ ] Which process holds secure input while the bug is live (`ioreg -l -w 0 | grep -i SecureInput`): not in AkiMCP's allowlist.
- [ ] Typing after the restart: owner, `docs/plan/backlog.md` § Runtime ledger I3.

## Result

**R1. OpenKey was in Vietnamese mode; every correction that needed a backspace was lost.** OpenKey answers a mark key in one of two shapes: it swallows the key, posts N backspaces, then posts the corrected letters as one keycode-0 event; or, when nothing needs deleting (`w` straight after a consonant gives `ư`), it posts only the letter. In `task-1797073742156`:

| Observed | Typed (Telex) | Reading |
|---|---|---|
| `go`, `tieng`, `viet`, `loi`, `khong`, `thuong`, `nay`, `hieu` | `gox`, `tieengs`, `vieejt`, … | the mark key is gone and nothing replaced it: OpenKey took the key, and its backspace-plus-letters burst left no trace |
| `thư`, `tư` | `thw`, `tw` + `j` | the lone `ư` landed; the dot of `tự`, which needs a backspace, did not |

OpenKey off would leave the mark keys in the text (`gox`); lost backspaces alone would leave the old letter beside the new one (`goõ`). Neither appears. One word does not fit: `tauri` in the detail is intact, where Vietnamese mode would have hooked `tau`; either the mode changed inside the detail or OpenKey's spelling check left the word alone. Not settled.

**R2. The predecessor's R1 is retracted.** `aki.devsync = 0` in OpenKey's Smart Switch memory is a consequence, not a cause: OpenKey records the mode for the frontmost app when the mode is switched by hand (`OnInputMethodChanged`). `task-1797073842816`, created 100 s after the report, is plain throughout with every English word intact (`sort`, `user`, `search`, `ux`, `pixel`, words Vietnamese mode reshapes: `sor` → `sỏ`), so it was typed in English mode after the owner switched. Smart Switch changes the mode only when another app comes to the front, and the switch key (⌃⇧Space) is not a modifier-only chord, so nothing in this app can flip it while typing.

**R3. Same code, same process: it worked, then it did not.**

- Owner-typed notes with diacritics, created in this same app process: 2026-12-08 06:22 (this project) and 2026-12-09 15:57 (`tachnhac.com`). First broken one: 2026-12-12 18:09. No build, config or code change sits between them.
- Changed on the Mac inside that window: the input-source list (HIToolbox `AppleInputSourceUpdateTime` 2026-12-12 03:20; enabled now: ABC, Apple Vietnamese Telex, Pinyin, Cangjie, Unicode Hex; Apple Telex was the last source used before ABC), and Deskflow's server started at 03:54:57 and still runs.
- aiobox, which types fine, started 2026-12-12 17:41, after both; this app and its WebContent process started 2026-12-04 22:01, before both. Both apps run tao 0.35.3 / wry 0.55.1, and aiobox's note field is the same plain `<textarea v-model>` with default attributes. What differs in setup, a borderless window (`decorations: false`) and the throttling opt-out (`keep_awake.rs`, `backgroundThrottling: "disabled"`), was already in place on Dec 8 and 9.

**R4. Candidates left. A restart clears both; neither is proven.**

- **a. State in the 8-day-old app or WebContent process** after the Dec 12 changes, losing OpenKey's backspace bursts. Fits every fact above; the mechanism is not observed. Whether other apps open since before Dec 12 03:20 show the same is not known.
- **b. Secure event input held by the app.** WebKit turns it on while a password field has focus; the only one is the Claude Profile API key. Weak: with secure input on, OpenKey receives no keys, so `thư` could not have been typed. Kept because the check is one command.

Ruled out: app JavaScript (above); a store write-back (1.38.0 writes a focused field only when the store is replaced, which reverts the whole field, not one syllable at a time; the working tree never writes a focused field, predecessor R4); Smart Switch (R2).

**Verification.** R1 and R2 read from the note text against OpenKey 2.0.5's source; R3 from `ps`, the plists and the notes files. Unverified: R4's mechanism. The restart that `npm run build:app` performs on 2026-12-12 is the experiment:

| After the restart | Means |
|---|---|
| Vietnamese types correctly | R4: the cause was process state; the mechanism stays unknown |
| still loses corrections in a fresh process | R4 is out; the cause is in this app's setup: compare a fresh `npm run tauri dev` with aiobox, field by field |

**Corroborating links:** `notes-vietnamese-ime.md` (predecessor; its R4 stands), `terminal-vietnamese-ime-root-cause-2.md` (OpenKey's output shapes, same source), `docs/plan/backlog.md` § Runtime ledger I3.

## Decision

- **No action in code:** nothing in this app's code explains a failure that started in a process that typed correctly three days earlier with the same code.
- **Action:** the app restart by `npm run build:app` on 2026-12-12, and the recurrence check in `docs/plan/backlog.md` § Runtime ledger I3.
- **Rejected: masking the API key with CSS instead of `type="password"`** so the app can never hold secure input. It weakens a security control to test the weakest candidate.
- **Cross-references:** `docs/plan/done/akiopen-sweep-dec12.md` I3 line corrected; the predecessor's R4 action (draft-based fields) still stands.

## Amendments

- 2026-12-13 · § R4, § Verification: after the 2026-12-12 `npm run build:app` restart (1.38.0, new process), the owner typed Vietnamese correctly in the in-app terminal (`móa ắn điếng`) and in the Global Note (`ắ moắ`). The first row holds: the cause was state in the old process (R4a); its mechanism stays unknown. The checklist's last item is done; `docs/plan/backlog.md` § Runtime ledger I3 is closed.

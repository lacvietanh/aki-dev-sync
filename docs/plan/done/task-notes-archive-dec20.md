# Task notes archive: the 83 closed notes of 2026-06-29 to 2026-12-17

Status: done 2026-12-20. Every note below was `done: true` in `.akidevsync/notes.json`, which is gitignored. 69 of them left that list on this date and 14 remain in the Tasks dialog: a closed note stays while it belongs to the two newest release lines (1.38, 1.39) or still waits on something outside, because that is when a fix gets reopened. Every id still resolves here, the 14 included, and this file is what the `task-…` ids cited in `docs/research/` and `docs/plan/` resolve to. The number in an id is the creation time in milliseconds.

Columns: what the note asked for, the release that answered it, and the doc that holds the detail when there is one. A release with no doc is described in that version's `CHANGELOG.md` section.

## Notes that set a rule

Four notes asked for more than a fix, and their answer is still binding:

| Note | Rule it left |
|---|---|
| `task-1783424457917` (1.9.3 lost the Antigravity account list) | A later version never removes or breaks what an earlier one did. `CLAUDE.md` § Regression Guard: a clear or reset is scoped to the one entity the bug is about, named by that scope, and tested with two or more entities present |
| `task-1787801054655` (state cached at startup) | Changing a setting never needs an app restart, because a restart closes every running terminal. Config is re-read on load, on Refresh and when its dialog opens (`docs/research/startup-cached-state-audit.md`) |
| `task-1791428905665` (PUSH froze the window) | A command that waits on a subprocess or the network runs off the UI thread. `CLAUDE.md` § NEVER BLOCK THE UI, `docs/research/push-freeze-diagnosis.md` |
| `task-1787393248179` (both PUSH and PULL badges lit) | The app explains what differs on the two sides and stops there: the agent briefing describes, it never advises or acts (`docs/plan/done/conflict-detection-and-agy-report.md`) |

## Sync, git and deploy

| Note | Asked for | Release | Detail |
|---|---|---|---|
| `task-1783414796467` | LAST ACT says which host was last used | 1.9.4 | |
| `task-1784248967533` | Git state shown by the icon alone, no text label | 1.11.0 | `docs/feat/git-operations.md` |
| `task-1785805733110` | Switch a project off so it is neither synced nor checked | 1.25.0 | `docs/plan/done/remaining-1.25.md` |
| `task-1786478823354` | `.akidevsync/` travels with Push/Pull | 1.24.0 | `docs/plan/done/batch-1.24-tabs-sync-buttons.md` |
| `task-1786480500476` | Change the host from the project table | 1.24.0 | `docs/plan/done/batch-1.24-tabs-sync-buttons.md` |
| `task-1787393248179` | Both badges lit: say what the two sides are, with an agent briefing | 1.32.0 | `docs/plan/done/conflict-detection-and-agy-report.md` |
| `task-1788551073576` | Default excludes for caches on both directions | 1.29.0 | |
| `task-1789604839325` | Project on/off switch in the table | 1.31.0 | |
| `task-1790401977743` | A Deploy action beside DEV and BUILD, always confirmed first | 1.32.0 | `docs/plan/done/deploy-action.md` |
| `task-1790490810608` | Deploy and hook badges on PUSH | 1.32.0 | `docs/plan/done/deploy-action.md` |
| `task-1790795991066` | Git remote links open again | 1.33.0 | |
| `task-1791428905665` | PUSH must not freeze the window | 1.33.1 | `docs/research/push-freeze-diagnosis.md` |
| `task-1793847578294` | The mirror confirm dialog must not list identical files as about to be overwritten | 1.37.0 | `docs/feat/sync-flow.md` |
| `task-1794976623103` | A refresh must not stack on one still running | 1.38.0 | `docs/feat/background-refresh.md` |

## Project table, settings and app data

| Note | Asked for | Release | Detail |
|---|---|---|---|
| `task-1782727844849` | Search Console link for web projects | 1.29.0 | |
| `task-1783512872262` | Open the newer of the local and remote `REPORT.html` | 1.9.5 | |
| `task-1783568412123` | Menu entry that installs the owner's agent rules | 1.10.1, renamed 1.29.0 | |
| `task-1783760190521` | DEV also opens the browser | 1.14.0, removed 1.15.0 | |
| `task-1784248926801` | Statusline Customizer in the global menu | 1.11.0 | |
| `task-1785240455997` | The name in the delete confirmation can be copied | 1.22.0 | |
| `task-1785676763350` | Project config inside the project | 1.32.0 | `docs/research/akidevsync-project-config-scope-2.md`, `docs/plan/done/settings-and-state-layout.md` |
| `task-1786479152841` | One button shape, size and gap for the whole app | 1.24.0 | `docs/plan/done/batch-1.24-tabs-sync-buttons.md` |
| `task-1786943338905` | F1, F2, F3 and F12 window keys, terminal title bar | 1.27.0 | `docs/plan/done/1.26.1-improve.md`, `docs/feat/window-presets.md` |
| `task-1786953511448` | App data under `~/.aki/devsync/` with a one-way move | 1.28.0 | `docs/plan/done/appdata-dir-to-aki-devsync.md` |
| `task-1787060503315` | F keys inside the terminal, title bar no longer covered by the changelog link | 1.28.0 | `docs/plan/done/fix-idle-gpu-webkit-compositor.md` |
| `task-1787563509967` | Leftovers of the old host field and menu names | 1.29.0 | |
| `task-1787704363138` | Cursor in the OPEN popup | 1.29.0 | `docs/feat/open-popup.md` |
| `task-1787801054655` | No setting that needs a restart to apply | 1.31.0 | `docs/research/startup-cached-state-audit.md` |
| `task-1788494882695` | Project Icon section in project settings | 1.29.0 | |
| `task-1789390613266` | When config is re-read from disk | 1.32.0 | `docs/plan/done/settings-and-state-layout.md` § D |
| `task-1789604877926` | Dropping a file on the window must not kill the page | 1.33.0 | |
| `task-1789760330816` | Copy a path by clicking its local or cloud icon | 1.31.0 | |
| `task-1793019455019` | Open Web away from the copy-path button | 1.36.0 | `docs/feat/project-table.md` |
| `task-1795492097791` | Check for a new version while the app stays open | 1.38.0 | `docs/feat/app-update-check.md` |
| `task-1786650061322` | High GPU use while idle | 1.25.0, 1.28.0 | `docs/research/perf-idle-gpu-cpu.md`, `docs/plan/done/fix-idle-gpu-webkit-compositor.md` |
| `task-1797073842816` | Find, filter and sort projects in a narrow window | 1.39.0 | `docs/plan/done/akiopen-sweep-dec12.md` |

## Notes and tasks

| Note | Asked for | Release | Detail |
|---|---|---|---|
| `task-1784086048971` | Notes stored in the project | 1.22.0 | `docs/plan/done/1.22.0-notes-json-ssot.md` |
| `task-1785241274153` | Global Note in narrow windows, smaller text area | 1.22.0, 1.24.0 | |
| `task-1786650384549` | Longer task details, one shared task engine for both dialogs | 1.27.0, 1.29.0 | `docs/feat/project-task-list.md` |
| `task-1796552135421` | Pinning a note just opened keeps it focused and in view | 1.39.0 | `docs/plan/done/akiopen-sweep-dec12.md` |
| `task-1796685735492` | Save while typing, and show edits made outside the app | 1.39.0 | `docs/research/notes-realtime-save-llm-api.md` |
| `task-1797073742156` | Vietnamese typing lost its marks in the note fields | no code cause; font fix in 1.39.0 | `docs/research/notes-vietnamese-ime-2.md` |
| `task-1797511038361` | Notes dialogs use a tall window, long details stay folded | 1.39.1 | `docs/feat/project-task-list.md` |

## Terminal

| Note | Asked for | Release | Detail |
|---|---|---|---|
| `task-1783018640628` | SSH opened two windows | 1.9.2 | |
| `task-1783617289052` | A different background colour over SSH | 1.10.1 | |
| `task-1785140794294` | List the external Terminal sessions | 1.22.0 | `docs/feat/in-app-terminal.md` |
| `task-1785141122176` | Font zoom | 1.22.0 | `docs/feat/in-app-terminal.md` |
| `task-1785221842033` | The phone keyboard must not cover the terminal | 1.22.0 | `docs/plan/done/terminal-mobile-keyboard-viewport.md` |
| `task-1785222038955` | The phone key row stays on one line | 1.22.0 | |
| `task-1785224633327` | Wider tabs | 1.22.0 | |
| `task-1785229882918` | Resizing keeps the app and the phone in step | 1.20.0, reworked 1.24.0 | `docs/plan/done/terminal-resize-authority.md` |
| `task-1785229940446` | The compose row uses the system font | 1.22.0 | `docs/plan/done/terminal-input-surface.md` |
| `task-1785229981185` | Shift, Tab and Ctrl as keys that hold | 1.21.0, 1.22.0 | `docs/plan/done/terminal-input-surface.md` |
| `task-1785256621246` | Pin a tab | 1.24.0 | |
| `task-1785326497871` | Shift+Enter in the compose row | 1.22.0 | `docs/plan/done/terminal-input-jul31.md` |
| `task-1785693552739` | SSH opens a new tab when one is already open | 1.23.0 | |
| `task-1785705227527` | A space after a paste doubled | 1.23.0 | |
| `task-1786447034693` | The panel button folds it, so it shows a chevron, not a cross | 1.24.0 | `docs/arch/terminal-stack.md` |
| `task-1786581837403` | The terminal as a column on the right | 1.25.0 | `docs/feat/right-dock.md`, `docs/research/terminal-stack-right-dock.md` |
| `task-1787272695603` | The OPEN popup always opens a new tab | 1.31.0 | `docs/feat/open-popup.md` |
| `task-1787274562374` | Longer tab names, tab list scrolls sideways | 1.29.0 | |
| `task-1787277872312` | A page reload lost which project a shell belongs to | 1.29.0 | `docs/research/terminal-tab-ownership-reload-loss.md` |
| `task-1789578868582` | No cap of five tabs | 1.31.0 | |
| `task-1789604852739` | Tabs come back after a quit | 1.37.0 | `docs/research/terminal-session-restore.md` |
| `task-1789958396853` | A terminal that opened and stayed blank | 1.32.0 | `docs/plan/done/terminal-pty-spawn-lock-isolation.md` |
| `task-1791079153587` | F1, F2 and F3 reach the app from inside the terminal | 1.33.0 | |

## Agent usage and statusline

| Note | Asked for | Release | Detail |
|---|---|---|---|
| `task-1783029570623` | Monitor local Claude Code, with a switch per monitor | 1.9.1 | `docs/feat/sync-check-and-usage-switches.md` |
| `task-1783424457917` | The Antigravity account list lost in 1.9.3 | 1.9.4 | `CLAUDE.md` § Regression Guard |
| `task-1783506970758` | Warn when the Claude Code statusline is missing, or install it | 1.10.1 | `docs/feat/statusline-customizer.md` |
| `task-1785230262786` | Quota read while agy runs in the in-app terminal | 1.22.0 | `docs/arch/usage-antigravity.md` |
| `task-1785805753407` | Allowlist for agy commands | 1.22.0, 1.29.0 | `docs/feat/agy-command-allowlist.md` |
| `task-1786947006171` | Remove the word Stale, show the age in minutes | 1.27.0 | `docs/plan/done/1.26.1-improve.md` |
| `task-1787103368182` | Several Claude Code accounts | 1.34.0 | `docs/arch/usage-claudecode.md` |
| `task-1789578897581` | The agy CLI reading stopped working | 1.33.1 | `docs/arch/usage-antigravity.md` |
| `task-1790294479640` | Claude Code `/usage` read without a session | dropped | `docs/research/claudecode-usage-FINAL.md` § 3 |
| `task-1792914025278` | A third Antigravity quota, shown as bars | 1.35.0 | `docs/plan/done/agy-argon4-quota-bars.md` |
| `task-1793019605935` | A marker for how far the window has run | 1.36.0 | `docs/arch/usage-claudecode.md` |
| `task-1795228278209` | The statusline was killed at agy's 5 s limit | 1.38.0 | `docs/plan/done/statusline-ctx-and-perf.md` |
| `task-1795372123724` | A window past its reset reads 0% | 1.38.0 | `docs/arch/usage-claudecode.md` |
| `task-1795434103996` | A bar at 100% stays red | 1.38.0 | `docs/arch/usage-antigravity.md` |
| `task-1795512715000` | Argon folded into the Gemini pool, no empty strip under the cards | 1.38.0 | `docs/research/ag-argon-merged-into-gemini-pool.md` |
| `task-1796408044518` | macOS RAM figure that matches a lagging machine | 1.39.0, reworked in 1.39.1 | `docs/research/statusline-macos-ram-metric.md`, `docs/plan/done/statusline-macos-ram-activity-monitor.md` |
| `task-1797485552875` | Orchestrator and Helium model names | 1.39.1 | `docs/research/ag-orchestrator-helium-dec19.md` |

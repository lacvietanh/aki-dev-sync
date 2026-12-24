# Project Table — column grid

> updated 2026-12-24 · v1.40.0

The main window's project list (`src/components/ProjectTable.vue`). This doc owns only the column-grid layout contract, not the individual buttons/badges inside each column — those are covered where they're introduced (e.g. `docs/feat/in-app-terminal.md` for the TERMINAL column).

## One real grid, two subgrids

`.projects-grid` is the only element with `display: grid; grid-template-columns: var(--grid-cols)`.
`.grid-header` and every `.grid-row` are `subgrid`s of it (`grid-template-columns: subgrid`), not independent grids that merely share the same `--grid-cols` value. `.grid-body` (the transition-group wrapper) sits between them as `display: contents` so it doesn't break the subgrid chain.

**Why it has to be one grid:** each column's `1fr`/bare track is really `minmax(auto, 1fr)` — its floor is the min-content width of whatever sits inside *that specific grid*. Two independent grids computed that floor separately: the header's SYNC cell holds only the short label "SYNC", a row's SYNC cell holds the full PUSH/DRY/PULL/LOG/gear button cluster — different min-content, different real pixel width, so the header drifted out of alignment with the rows below it. A single grid with subgrid children shares one auto-floor computed once across all of them, so this can't happen no matter what any individual row's content needs. Fixed 2026-07 (`CHANGELOG.md` "no longer drifts out of alignment"), tracked as verify item U1 in `docs/plan/done/verify-pending.md` — confirmed 2026-08-15 at the 420px floor on a real window.

## Column widths (`--grid-cols`)

Seven tracks, in DOM order: project info, TASKS, GIT, SYNC (PUSH/DRY/PULL and the last-action line), TERMINAL, ACTION (OPEN, refresh), LOG + config. SYNC sits before TERMINAL and ACTION so the controls the owner works with (name, tasks, git, push/pull) fill the left part of the table, the part that stays visible when other windows cover the right (owner, 2026-11-16). LOG and config are the least used and stay at the far right, where they always were.

- **Wide** (`.projects-table-container`, default): `minmax(12rem, 2fr) 2.5rem 2.5rem auto 2.5rem 7rem 1fr`
- **Narrow** (`≤700px`, `RULE-stack-tauri`-style breakpoint shared app-wide): `minmax(7.5rem, 2fr) 2.1rem 1.9rem auto 2.0rem 4.2rem 1fr`

Two tracks flex, 2:1 as before: **project info** (`minmax(_, 2fr)`) and the last track, **LOG + config** (bare `1fr`, i.e. `minmax(auto, 1fr)`). **SYNC** is `auto`: the width of PUSH/DRY/PULL, so it starts right after GIT at any width. Measured 2026-11-16 at the 436px right-dock cap: name 0-120, TASKS 126-160, GIT 166-197, PUSH/DRY/PULL 203-293, TERMINAL 299-331, OPEN 336-368, refresh 374-406, LOG 411-443, config 449-481. The grid is ~50px wider than the column there, as it was before the reorder, and the part past the edge is still LOG/config. Neither button-cluster track gets an explicit length or `minmax(Nrem, 1fr)` — an explicit length *replaces* the free min-content floor instead of adding to it, and every rem guess tried so far ended up smaller than the PUSH+DRY+PULL+LOG+gear cluster's own icon-only width (~176px at the narrow breakpoint), crushing the buttons into each other. Let the `auto` and bare `1fr` floors stand instead of re-guessing a fixed minimum.

## Host select

A linked computer is one group in a row's host select: its names as the group label, `<last route> (auto)`, then `<name> only` for each name (`auto` alone until the first route is chosen). A choice there applies to every project on that computer, and the select is disabled while a newly picked name is compared with the stored one. A name in no link is a plain option, as before. Behaviour and rules: `docs/feat/ssh-links.md`.

## Sort and filter

View only, entered through the existing header label (`PROJECTS (n)` / narrow `PJ (n)`, a button in `col-project-info-header`): no extra row, banner or column. State and logic live in `src/composables/useProjectView.js`; the popup is the global `.open-popup` shell (`pin-left is-dropdown`, `docs/feat/open-popup.md`) anchored to that label, classes `.view-*` in `main.css`.

- **Popup:** a filter input (focused on open, `Enter` closes) and one row of choices: Manual (default) · Name · ID · User · Activity. Clicking the active choice flips asc/desc; a new choice starts at its natural direction (Activity newest first, the rest ascending). A project with no value for the key (never synced, no remote host) goes last in either direction.
- **Active state, no new element:** the label turns cyan and the count reads `(k/n)` while a filter hides rows; its tooltip names the sort and filter. A filter that hides everything shows the existing empty-state block with a `Clear filter` button.
- **Never writes the store:** `projects` and `projects.json` keep their order; `viewProjects` is a computed copy. Drag-to-reorder is on only for Manual with no filter (`isManualView`); otherwise the drag handle is inert with a tooltip saying why, so `reorderProjects` can never be called with a sorted or filtered order.
- **Persistence:** the sort (`{key, dir}`) is a per-device view pref in `localStorage` key `aki-project-sort`, the same mechanism as the other view prefs (glass effect, sync-check switch, dock layout). The filter text is session-only; `Esc` clears it first (a second `Esc` closes the popup, and the log panel's own `Esc` stays out of the way while the popup is open) and `×` clears it too; an IME's own `Enter`/`Esc` while composing is ignored.
- **Filter match:** every whitespace-separated term must appear in the name, id, local path or remote host, case-insensitive and diacritics-insensitive (`đ` = `d`).
- **Field meaning:** Name = `projectDisplayName` (name, else the folder name); ID = `project.id` (a project created in-app gets `project-<creation ms>`, so it orders by creation; numeric-aware compare); User = the `user` of a `user@host` remote host, else the `User` that `~/.ssh/config` gives the host alias, else the host itself, ties broken by host (stored hosts are bare aliases, so the config decides: `useProjectView.js` reads it through `read_ssh_config`, which a phone companion may call too, on app start and each time the popup opens; `Host` patterns are matched in file order with the first `User` winning as ssh does, `Match` and `Include` are ignored, and a failed read leaves the host as the user); Activity = `last_sync_time`, the figure LAST ACTION shows (the newest sync across hosts - the frontend keeps no per-project git-refresh timestamp).
- **Shortcut:** `⌘F` opens the popup from anywhere except a focused terminal or an open modal (`ProjectTable.vue` owns the listener; listed in `KeyboardShortcutsModal.vue`).

## Changing this layout

- Both `--grid-cols` values (wide + narrow) live only in `ProjectTable.vue` — there is no other copy to keep in sync.
- Adding, removing, or resizing a column: edit `--grid-cols` in both breakpoints, and check the matching `.grid-header-cell`/`.grid-row-cell` order lines up positionally (subgrid has no named columns — track N in `--grid-cols` is cell N in DOM order, in header and row alike).
- Never make SYNC (or any button-cluster column) a fixed `minmax(Nrem, 1fr)` — see above.

## Related

- `docs/plan/done/verify-pending.md#u1` — the 420px-floor runtime check for this layout; confirmed passed 2026-08-15.
- `docs/plan/remaining-1.22.md` PT-DOC — the decision record for why this doc exists (it didn't until 2026-08-01, despite the table being the app's primary surface).

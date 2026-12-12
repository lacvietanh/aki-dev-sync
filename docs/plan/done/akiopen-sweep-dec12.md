# Plan: akiopen sweep — every pending item of 2026-12-12

Status: done 2026-12-12 on the working tree, not committed. Runtime checks only the owner can run are in `docs/plan/backlog.md` § Runtime ledger.

Run: akiflow dispatch, mode execute, against `1b77108` (1.38.0). Room record: `bien:~/.aki/agent-council/aki-dev-sync/2026.12.12-1917-akiopen-all/` (chat.md, checklist.md, one report per lane, review.md).

## Requirements (owner's words)

- REQ-1 "tối đa 4subagent" — met: 4 subagents; review was cross-review by resumed lanes.
- REQ-2 "dùng model hợp lý để hiệu quả chi phí" — sonnet for statusline and projects (decision fixed by the lead), opus for notes (diagnosis without a runtime) and readme (content/UX judgment).
- REQ-3 "thực hiện tất cả những /akiopen" — I1–I6 below. Not executed: `dev/html-render/**` mock refresh (uncommitted since 2026-12-05, not this run's work) and `docs/plan/v2-uniplatform-windows-linux-mvp.md` (waits on the owner approving Phase 0).
- REQ-4 "cho một subagent phân tích kỹ lưỡng sâu rộng về mặt content, ux, tâm lý" — the Gmail feedback "Your best feature is hiding" (2026-12-11) on the README.

## Items

- [x] I1 · `docs/plan/done/fix-statusline-macos-jq-path.md` — local shell spawns go through `system::create_command` (+ `~/.local/bin`), the statusline script appends the macOS dirs; `aki-rlcache` v11. Review: PASS.
- [x] I2 · note `task-1796408044518` — macOS RAM % = (active + wired + compressor) × page size / hw.memsize from `vm_stat`; no swap sign (decided). Review: PASS.
- [x] I3 · note `task-1797073742156` — first verdict (OpenKey Smart Switch remembers English) retracted the same day; the review PASS covered that verdict. The note shows OpenKey was on and its backspace corrections were lost; no code cause; the `build:app` restart is the test (`docs/research/notes-vietnamese-ime-2.md`, backlog ledger I3).
- [x] I4 · note `task-1796685735492` — drafts saved within 400 ms, on blur, on close and before the window closes; saves patch only the edited task (Rust merge); open dialogs pick up outside writes within 2 s; LLM API research in `docs/research/notes-realtime-save-llm-api.md`. Review: PASS, 6 low defects fixed after review. Known limit: ⌘Q / Dock Quit do not wait (no delayable quit event).
- [x] I5 · note `task-1796552135421` — a pinned or wished task stays focused and in view. Review: PASS.
- [x] I6 · note `task-1797073842816` — PROJECTS label / ⌘F popup: filter + Manual / Name / ID / User (from `~/.ssh/config`) / Activity; view-only, drag locked while sorted or filtered. Review: PASS, M1 + 3 low fixed after review.
- [x] REQ-4 · README rewritten: problem sentence, 5 feature lines, 3-step quick start verified against the repo (fixed a wrong `-arm.dmg` install step and an unstated `~/.ssh/config` dependency). Analysis: `docs/research/readme-first-impression.md`. Review: 5/6 PASS, the FAIL and 5 defects fixed after review.

## Verification

`cargo test` 406 passed, 0 failed (`~/.aki/mcpsv/task-logs/notes-rf-cargo-full.log`, 19:17) · `npm run build` built (`notes-rf-npm-build.log`, 19:17, after the last frontend edit at 19:10) · `npm run test:tasks` 2/2 (`statusline-test-tasks-1.log`) · `test:ui-audit` 10/10 and `audit:ui` exit 0 (`projects-audit-ui-2.log`) · `release_lint --latest` exit 0.

## Not done here (owner's call)

- GitHub About/topics text proposed in the readme lane report — outward-facing, not applied.
- First-run ideas from the README analysis: empty-state hint when `~/.ssh/config` has no host, quick start in IntroModal, default remote path `~/<folder>`; no LICENSE file in the repo.
- `notes_cli.py` (akidevsync-notes skill, outside this repo) writes the file in place; re-read before write plus temp-file rename would close the millisecond race with an app save.

## Close-out (Claude meter, tokens)

| Seat | Model | Output | Cache write | Cache read |
|---|---|---|---|---|
| lead | opus | 269,136 | 644,589 | 26,220,660 |
| notes | opus | 909,344 | 3,718,031 | 92,319,877 |
| readme | opus | 240,952 | 2,880,014 | 24,117,431 |
| statusline | sonnet | 269,850 | 2,811,248 | 32,635,072 |
| projects | sonnet | 310,881 | 3,263,193 | 54,117,233 |
| total | | 2,000,163 | 13,317,075 | 229,410,273 |

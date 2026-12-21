# README first impression: what a first-time visitor needs before they install

Status: amended 2026-12-21

## Start time

2026-12-12 18:58 (UTC+7), last released version 1.38.0.

## Initial purpose

An unsolicited growth-marketing email (2026-12-11) claimed the README costs users in two ways: no quick start near the top, and no plain sentence saying what problem the app solves. Question: are those claims true, are they the biggest first-impression problems, and what does a first-time visitor to the GitHub repo page need in the first screen to decide, install and reach a first successful sync?

Context at the time: macOS-only app, one primary audience (solo developer, git on a Mac, AI agent on a remote box over SSH; `docs/biz/backbone.md`), no revenue path (personal tool, donations), the public repo at 6 stars and 3 forks, release `.dmg` not signed with an Apple Developer ID and installed through `RUN BETA.command`. Growth is not a goal in `biz/`; the measure here is whether a visitor from the target segment can install and sync without a dead end, and whether a non-target can tell in seconds that the app is not for them.

## Strategy

- Walk the README as a first-time visitor from the target segment (`METHOD-ux-psych.md` B1), measuring position and length rather than judging by feel.
- Fact-check every install and first-run step against the code and the release itself, not against the existing README.
- Test the email's two claims against the measurements, then look for what it does not mention: wrong facts, missing prerequisites, unanswered anxiety at the install decision (`RULE-biz.md` C2), consistency with `docs/biz/` and the GitHub About text (`RULE-biz.md` C4).
- Critique the chosen structure before writing (`METHOD-deep-think.md` B3).

## Checklist

- [x] Measure the README: words, section positions, feature-table cell sizes.
- [x] Read the public repo metadata and the last three releases through the GitHub API.
- [x] Verify the install path: `scripts/post-build.js` asset naming, `scripts/installer/RUN BETA.command`, `scripts/installer/README.png`, `docs/ref/install-desktop.md`, `src-tauri/tauri.conf.json`.
- [x] Verify the first-run path: empty state (`ProjectTable.vue`), Add Project defaults (`useProjectConfig.js` `createNewProject`), the Remote Host list (`ssh.rs` `get_ssh_hosts`), the config dialog (`ProjectConfigModal.vue`), the first-sync and mirror confirms (`useSync.js`), the remote folder creation (`sync.rs`), rsync version handling (`sync.rs`, `system.rs`).
- [x] Check what the app writes outside the project (`scripts/provision-claudecode.sh`, `docs/arch/usage-claudecode.md` § 3).
- [x] Compare the README, `IntroModal.vue`, the overview image and the GitHub About text against `docs/biz/backbone.md`.
- [x] Critique the structure; rewrite the top of `README.md`.

## Result

**Who arrives (unverified: GitHub traffic data is visible only to the owner).** Likely sources are the repo's homepage link (`akitao.com/pj/aki-dev-sync/`), the owner's own posts, and GitHub search or topic pages. A visitor from a post already half-knows the pitch and wants to know whether it fits their setup and how to install it; a visitor from search wants to know what it is. Both need, in the first README screen: what problem it solves, whether they are the audience, what their machines must already have, and the install steps.

**R1. Email claim 1 holds: the install steps sat at the bottom.** The README was about 5,900 words; `## Install` started after about 5,500 of them (93% down). Between the top and the install steps sat a 30-row feature table whose median cell is about 110 words and whose largest (In-app Terminal) is about 950. On the GitHub repo page the README itself starts only after the file list, so the first README screen is all a skimming visitor reads.

**R2. Email claim 2 holds for the text, not for the image.** The only text summary was `macOS app (tauri v2) for my workflow: rsync code between local-remote. Antigravity IDE for local ... ClaudeCode on remote with shared Claude MAX plan. Live monitor Local AG & remote CC quota limit`: personal framing, abbreviations (AG, CC, MAX) and no problem statement. The overview image does state the problem and audience well ("Code on your Mac. Let AI agents work on an SSH box. Keep both sides in sync."), but at README width its text renders at roughly a third of its size, and image text is invisible to search, to AI crawlers and to readers who skip images.

**R3. The install step was wrong (missed by the email).** The README told Apple Silicon users to download `Aki-DevSync-vX.X.X.BUILD-arm.dmg`. Releases 1.36.0, 1.37.0 and 1.38.0 each carry one asset, `Aki-DevSync-v<version>.<HHMM>-uni.dmg`; no `-arm.dmg` is published. A first-time visitor following the README looks for a file that does not exist.

**R4. A hard prerequisite was unstated, and its absence is a first-run dead end (missed by the email).** The project dialog's Remote Host is a `<select>` filled only from `Host` lines in `~/.ssh/config` (wildcards skipped). With no such line the list is empty and a new project silently gets `remote_host: "localhost"`. The README said only "an SSH host you can reach". Also unstated: the remote needs `rsync` (rsync over SSH runs rsync on both ends), and the GUI-spawned `ssh` has no terminal to type a password into, so login must work with a key. The in-app empty state ("No projects found. Add one to get started.") does not mention the requirement either.

**R5. A risky default was unexplained.** A new project gets `remote_path: "~/"`, `dry_run: true`, `delete_on_push: false` and `delete_on_pull: true`. Leaving the remote path at `~/` pushes the project's files straight into the remote home folder. PULL mirrors by default; the app does list every file it would delete, or overwrite while the local copy is newer or the same age, and asks first (`useSync.js`), and `.git/` is excluded from PULL by default, but none of this was on the path a newcomer reads.

**R6. Install anxiety was answered too late (missed by the email).** For a stranger, a `.command` script that creates a code-signing certificate in the login keychain is the dominant anxiety at the install decision. The README did explain RUN BETA, but at 93% down and without saying why it exists (no Apple Developer ID: `tauri.conf.json` has no signing identity) or linking its source. The safety defaults that answer the second anxiety (will it delete my files?) were spread across one long table cell. Nothing said what the app leaves on a machine, including the block it adds to `~/.claude/statusline-command.sh` to read Claude Code quota.

**R7. One story, three tellings.** `docs/biz/backbone.md`, the overview image and `IntroModal.vue` agree on the split-workflow story. The GitHub About text says "optimizing multi-project and multi-remote SSH dev workflows: maximize Claude Code and Antigravity capabilities ... full mobile remote control", which leads with breadth instead of the problem. Its topics are generic (`app`, `application`, `application-code`, `dev`, `dev-central`, `development`, `devops-tools`, `devtools`, plus four tauri variants) and include none of `rsync`, `ssh`, `macos`, `claude-code`, `antigravity`. The repo has no LICENSE file.

**R8. What the email gets wrong.** Its subject ("Your best feature is hiding") never names the feature, and both claims fit almost any README, so it reads as a template; the claims still hold here (R1, R2). Its literal fix, "three lines showing install, run and first result", does not fit a GUI app that needs an SSH host: the honest quick start is a prerequisite line plus three steps. Its premise that stars are the goal conflicts with `docs/biz/backbone.md` (no revenue path, deliberately narrow audience). The larger defects were R3 to R6.

**Positioning check:** `docs/biz/backbone.md` needs no change; the rewrite restates its audience and USP and keeps its non-target line.

### Structure chosen and its critique

Top of README, in order: a one-sentence problem, a two-sentence identity and audience paragraph (with the non-target line), five feature lines in USP order, a quick start (prerequisite line, then Install, Add a project, Push then pull, then one paragraph on PULL mirroring), the overview image, then `About RUN BETA` (why it exists, what it does, older installer names, what the app leaves on a machine). Everything that followed before (How it works, Who is this for, All features, Under the Hood, Tech Stack, Build from source, Documentation, Donate) stays, unchanged apart from two heading renames.

- **Steelman of the smallest change (leave the image at the top, move Install up):** the image already states the problem and audience and is the strongest visual proof that the app is real. Rejected because it leaves R3 to R6 in place: moving a wrong install step and a hidden prerequisite higher sends people into the dead end faster.
- **Attack on the chosen structure:** the screenshot now appears after the quick start, so the first README screen is text only and may read as less concrete. Accepted: the image is about one screen down, and the text carries what the image cannot (searchable problem statement, prerequisites, correct asset).
- **Inversion (how to guarantee a failed first run):** a filename that does not exist, a prerequisite nobody mentions, an unexplained keychain script, jargon in the summary. All four were present; all four are addressed.
- **Pre-mortem:** six months on the quick start lies again because the installer is renamed (it has had three names: up to 1.32.0, 1.33.0 to 1.36.0, now RUN BETA) or the asset naming changes. Mitigation: the quick start names no build number or architecture suffix and links `releases/latest`; RUN BETA is the only name it depends on.
- **Second-order effects:** the README's long feature table is still there (docs.B3 wants the README focused on setup and entry-level use), and the in-app empty state, the in-app guide and the GitHub About text still tell the old story until changed (see Decision).

### Verification

- README measurements: word counts by script over the README as it stood at 1.38.0 (the uncommitted sort-and-filter row adds about 110 words to the table).
- Release assets and repo metadata: GitHub REST API (`/repos/lacvietanh/aki-dev-sync`, `/releases`), read 2026-12-12; download counts at read time 7 (1.36.0), 4 (1.37.0), 5 (1.38.0).
- Every quick-start step traced to code: asset naming `scripts/post-build.js` `renameNative`; RUN BETA behavior `scripts/installer/RUN BETA.command` (identity creation, `codesign`, install target choice, `xattr -cr`, `open`); block-and-retry path `scripts/installer/README.png` step 3; Add Project and defaults `src/composables/useProjectConfig.js` `createNewProject`; host list `src-tauri/src/ssh.rs` `get_ssh_hosts`; dialog labels `src/components/modals/ProjectConfigModal.vue` (Remote Host, Remote Destination Directory, "PULL with --delete"); remote folder creation `src-tauri/src/sync.rs` (`mkdir -p` before rsync); first-transfer confirm and mirror preview `src/composables/useSync.js` (`hostHasSyncHistory`, `get_sync_delete_preview`, `get_sync_overwrite_preview`); SSH terminal opening in the remote folder `docs/feat/in-app-terminal.md` (`mkdir -p && cd`); `.git/` in `DEFAULT_PULL_EXCLUDES` `src/composables/projectConfigPure.js`; Claude Code quota files `scripts/provision-claudecode.sh`.
- Not verified by running: the app was not installed from a release DMG on a clean Mac for this doc, so the Gatekeeper wording in step 1 rests on `README.png` and `docs/ref/install-desktop.md`. The key-login requirement rests on how `ssh` behaves without a terminal, not on a test with a password-only host.
- Behavioral signal (`METHOD-ux-psych.md` C4): release download counts and install questions in issues after the change. At about five downloads per release the numbers are too small to attribute a change to the README; say so rather than claim one.

### Corroborating links

- `docs/biz/backbone.md` (audience, USP, no-moat, no revenue path)
- `docs/ref/install-desktop.md` § DMG to hand to a person (RUN BETA, README.png, release DMG contents)
- `docs/research/sync-host-safety.md` R3 (why the first transfer to a host asks)
- `docs/feat/sync-flow.md` (dry run, mirror, degrade path on stock macOS rsync)
- `dev/html-render/overview.jpg` (the image's own problem statement)

## Decision

**Action:** `README.md` top rewritten: problem sentence, identity and audience paragraph, four feature lines, quick start with the prerequisite line and three verified steps, the PULL mirroring note, the image, `About RUN BETA` with what the app leaves on a machine. The old `Install (macOS)` section and its wrong `-arm.dmg` line are gone; its RUN BETA detail moved into `About RUN BETA`. `The Model` and `Who is this for?` are removed, their lines not already at the top folded into the identity paragraph; `Features` is renamed `All features`, its content unchanged except the Sort & Filter row's User definition (see Amendments).

**No action in this change (outside its file scope or the owner's call), proposed:**

- GitHub About text: "Free macOS app: keep git on your Mac, let Claude Code or Antigravity work on an SSH box, and sync both sides with one click (rsync over SSH, .git included, no throwaway commits). Shows the agents' real quota." Topics: `macos`, `macos-app`, `rsync`, `ssh`, `file-sync`, `remote-development`, `claude-code`, `antigravity`, `ai-agents`, `ai-coding`, `developer-tools`, `tauri`, `tauri-app`, `vue`.
- Empty state in `ProjectTable.vue`: when `~/.ssh/config` has no host, say so and point at ☰ → Edit SSH Config instead of letting a project be created against `localhost`.
- `IntroModal.vue`: open with the same three steps; today it never opens on its own (only the header's Intro button calls `openIntroModal`).
- Default remote path: `~/` invites pushing into the remote home folder; a default of `~/<folder name>` would make step 2 one field shorter.
- The 30-row feature table: one line per feature in the README, detail moved to `docs/feat/` docs, each row keeping its pointer.
- A LICENSE file: without one the code is all rights reserved; installing is unaffected.
- `scripts/installer/README.png`: no change needed; it already covers the block-and-retry path.

**Cross-references:** `docs/biz/backbone.md` (agrees, unchanged), `src/components/ProjectTable.vue` (empty state), `src/components/modals/IntroModal.vue`, `src/composables/useProjectConfig.js` (`createNewProject` defaults), `docs/ref/install-desktop.md`, `docs/index.md` (lists this doc).

## Amendments

- 2026-12-12 · § Structure chosen and its critique, Pre-mortem: the installer names by release are `Install (double-click + password).command` up to 1.32.0, `Install Aki Dev Sync.command` in 1.33.0 to 1.35.0, `RUN BETA.command` from 1.36.0 (`CHANGELOG.md` [1.33.0], [1.36.0]). The README no longer lists the older names.
- 2026-12-12 · § R5: PULL in mirror mode asks (typed project name) only when at least one local file would be deleted or overwritten while the local copy is the same age or newer, or when that check fails; with nothing at risk it pulls without asking, and a `REPORT.html` unchanged since the last sync is deleted without asking (`useSync.js` `startSync`).
- 2026-12-12 · § R6: two more install facts belong at the decision point: RUN BETA quits a running copy of the app (`killall`), which closes its in-app terminals, and imports the signing key with `security import -A`, which lets any app on the Mac use it without a prompt. Both are now stated in `About RUN BETA`.
- 2026-12-12 · § Structure chosen and its critique: `How it works` and `Who is this for?` are removed rather than kept; their lines not already at the top (Mac as git source of truth, heavy builds on a server, code kept on your own server when the work machine is locked down, moving between devices without junk commits) moved into the identity paragraph. The Phone remote bullet is cut: it is a preview outside the job and USP in `docs/biz/backbone.md`, its plain-HTTP LAN pairing caveat does not fit a bullet, and both the overview image and the feature table row (which keeps the caveat) still show it. The safety bullet now states that PULL mirrors by default.
- 2026-12-21 · § Decision, the "A LICENSE file" proposal (and R7's "no LICENSE file"): closed on the owner's word that the licence has always been in place; how it stands is in `docs/biz/backbone.md` § Product boundaries.
- 2026-12-12 · README Sort & Filter row: User is the `user` of a `user@host` remote host, else the `User` that `~/.ssh/config` gives the host alias, else the host, ties broken by host (`useProjectView.js` `projectUser`, `docs/feat/project-table.md`).

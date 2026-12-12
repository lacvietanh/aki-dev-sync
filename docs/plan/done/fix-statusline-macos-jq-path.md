# Plan: macOS < 15 LaunchServices PATH missing jq in local shell & statusline

Status: done 2026-12-12 (created 2026-12-09 against v1.38.0; shipped under `[Unreleased]`, `cargo test` exit 0, 403 passed).

## 1. Problem

Reported on macOS 12.2.1 (arm64) with the app launched from Finder/Dock and `jq` installed at `/usr/local/bin/jq` and `~/.local/bin/jq`: clicking **Apply** in Statusline Customizer fails on `local` with:

`jq not found on PATH - install jq, then Apply again (nothing was changed)`

- macOS GUI apps launched via LaunchServices inherit only `PATH=/usr/bin:/bin:/usr/sbin:/sbin` (they do not load `~/.zshrc`).
- Unlike macOS 15+, macOS < 15 does not ship `/usr/bin/jq`.
- Confirming workaround reported: running `launchctl setenv PATH "/usr/local/bin:$HOME/.local/bin:/usr/bin:/bin:/usr/sbin:/sbin"` and reopening `"Aki Dev Sync"` makes Apply succeed immediately.

## 2. Root Cause (verified against code)

| Surface | Current code | Effect under LaunchServices `PATH` |
|---|---|---|
| Local shell dispatch funnel (`src-tauri/src/remote_shell.rs:114-129`, `spawn_shell`) | `local == true` spawns bare `Command::new("sh")` directly without seeding `PATH` (unlike `src-tauri/src/pty.rs:583-589`, and `system::create_command` at `src-tauri/src/system.rs:6-19` also omits `$HOME/.local/bin`) | Fails `command -v jq` in `apply_statusline_config` (`src-tauri/src/statusline.rs:293, 319, 507`), `apply_gemini_allowlist` (`src-tauri/src/gemini_allowlist.rs:18, 50`), and `provision_agent_usage_sync` (`src-tauri/src/agent_usage/claudecode.rs:60` → `scripts/provision-claudecode.sh:40, 42`); also hides Homebrew `gtimeout` from `bounded_remote_sh` (`src-tauri/src/remote_shell.rs:163-164`) |
| Unified statusline script (`src-tauri/src/statusline-unified.sh`) | Currently has **no** `PATH` line at all (cf. `scripts/get-antigravity-usage.sh:3` which sets `/usr/local/bin:/opt/homebrew/bin`, without `$HOME/.local/bin`) | Invokes `jq` (lines 57, 69, 79, 83, 94, 100, 116, 122, 142, 147, 242, 526), `claude` (line 56), and `timeout`/`gtimeout` (line 55); fails if spawned by a GUI-launched IDE/CLI on macOS < 15 without login-shell `PATH` |

## 3. Proposed Fix

1. **Extend `PATH` in the single local shell funnel (`src-tauri/src/remote_shell.rs`):** inside `spawn_shell` when `local == true` (`#[cfg(target_os = "macos")]`), prepend `/opt/homebrew/bin:/usr/local/bin` and `$HOME/.local/bin` (when `HOME` is set) to the spawned `Command`'s `PATH`. Fixing at this single dispatch funnel (`CLAUDE.md` / `RULE-stack-tauri.md` A2) covers `apply_statusline_config`, `apply_gemini_allowlist`, `check_statusline_status`, `bounded_remote_sh`, and `provision_agent_usage_sync` without duplicating `export PATH=...` inside individual shell installer strings.
   - Check during implementation whether to unify macOS `PATH` seeding with `system::create_command` (`src-tauri/src/system.rs:6-19`) so `$HOME/.local/bin` is included consistently across local `Command` spawns.
2. **Add `PATH` seeding to `src-tauri/src/statusline-unified.sh`:** prepend `/opt/homebrew/bin:/usr/local/bin` and `$HOME/.local/bin` to `PATH` near the top of the template so users who install `jq` without Homebrew/sudo (`~/.local/bin/jq`) or via Homebrew (`/opt/homebrew/bin`, `/usr/local/bin`) are covered when the statusline runs outside an interactive shell.
   - Note: placing the line outside `# aki-rlcache v10` / `# aki-agquota v4` leaves existing block-hash tests untouched (`docs/feat/statusline-customizer.md` § Quota cache), meaning installed scripts pick it up on manual Apply unless `# aki-rlcache` is explicitly bumped for launch-time CC auto-repair (decide at implementation time).

## 3a. Decisions

- `Decided: share the seed through system::create_command, not a second helper in remote_shell.rs · because create_command already is the macOS seeding funnel for every local spawn (git, ssh, rsync) and only lacked ~/.local/bin, so one function now owns the list and spawn_shell stops being the one local spawn that skipped it · rejected a seed string built inside spawn_shell (a second copy of the list, the drift this plan found) · reopen if a local spawn needs a different order` (pty.rs keeps its own list: it also seeds `~/.claude/local` and puts `~/.local/bin` first for a login shell, and is outside this plan's files).
- `Decided: bump # aki-rlcache v10 to v11 with no block text change · because the PATH seed and the RAM reading sit outside the marker blocks, and only a bumped marker makes the launch pass rewrite Claude Code hosts, so the owner does not have to Apply on every host · rejected leaving v10 (a host keeps the old RAM reading and a stripped PATH until someone clicks Apply, and nothing flags it) · reopen if rewriting a remote Linux host for no behavior change proves noisy` (the pinned hash is unchanged, only the pinned version moved).
- `Decided: append the dirs in the script, prepend in the app's shell · because the script is a guest in the caller's PATH and must not shadow its jq or claude (a Homebrew claude would also shadow the test stub), while the app owns its children's environment and create_command already prepends · rejected prepending in the script as § 3 first proposed`.

## 4. Steps

- [x] Extend `PATH` for `local` shell spawns: `remote_shell::spawn_shell` now builds its local `sh` with `system::create_command`, whose seed gained `$HOME/.local/bin` (`macos_cli_path`). Tests: `macos_cli_path_seeds_install_dirs_ahead_of_a_launchservices_path` (the seeded string), `a_local_shell_sees_the_macos_install_dirs_in_both_modes` (the child's real `PATH`, plain and bounded).
- [x] Add `PATH` seeding near the top of `src-tauri/src/statusline-unified.sh` (appended, macOS only, outside both marker blocks); `cargo test` runs the whole statusline suite.
- [x] Verify under a stripped LaunchServices-equivalent environment: the dev Mac runs macOS 26 with `/usr/bin/jq`, so `/usr/bin` cannot be stripped from a proof there. `macos_script_finds_a_user_installed_jq_when_the_launch_path_has_none` runs the script with `PATH=/bin:/usr/sbin:/sbin` (no `/usr/bin`): a control run proves `jq` is hidden, the seeded run finds a `jq` in `$HOME/.local/bin`. The `apply_statusline_config` and `apply_gemini_allowlist` installers resolve `jq` through the same funnel, pinned by the child-`PATH` test above. Still unproven end to end: a macOS < 15 machine without `/usr/bin/jq`, launched from Finder, clicking Apply (needs that OS).
- [x] Sync `docs/feat/statusline-customizer.md` (§ Runtime PATH, § RAM reading) and `docs/feat/agy-command-allowlist.md`, move this plan to `docs/plan/done/`, update `docs/index.md`.

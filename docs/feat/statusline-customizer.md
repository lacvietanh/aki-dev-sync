# Statusline Customizer

> updated 2026-12-24 · v1.40.0

Builds a statusline script from a visual field editor and pushes it - plus the CLI's own settings key - to the local machine and any configured remote host. SSH names linked as one computer are one row, written once through whichever name answers (`docs/feat/ssh-links.md`).

**One physical script serves both CLIs.** It is installed byte-identically at two paths and works out at run time which CLI is running it, from its own invocation path (`$0`):

| CLI | Installed at | Also patched |
|---|---|---|
| Claude Code | `~/.claude/statusline-command.sh` | `statusLine.type`/`.command` in `~/.claude/settings.json` |
| AGY CLI | `~/.gemini/antigravity-cli/statusline.sh` | `statusLine.type`/`.command`/`.enabled` in `~/.gemini/antigravity-cli/settings.json` |

Both halves are mandatory: a CLI runs nothing until its settings name the file. AGY ships `statusLine: {type: "", command: "", enabled: true}` - willing, but pointed at nothing - so writing only the script produced a statusline that never appeared. AGY gets an absolute path rather than a `~/…` one, since nothing documents whether it expands a tilde.

```sh
case "$0" in
  */.gemini/*) CLI="AG" ;;
  *)           CLI="CC" ;;
esac
```

`CLI` decides exactly four things: whether the `aki-rlcache` block runs, which on-disk file the account falls back to, the two letters on the tag, and whether the agy plan-tier record is written. Everything else is identical, so there is no "CC dialect" and "AGY dialect" to keep in sync. Earlier attempts guessed the CLI from payload fields; both CLIs turned out to send `.model` as an object, so no payload gate could tell them apart. The install path can't be wrong.

Which targets an Apply writes is the "Apply to" checkbox pair in the modal header; both are ticked by default and the choice persists (`aki-statusline-targets`). An empty selection is rejected by the backend rather than silently falling back to one target.

Code: `src/components/modals/ClaudeSettingModal.vue` (UI + live preview), `src-tauri/src/statusline-unified.sh` (the script), `src-tauri/src/statusline.rs` (patching + rollout).
Related: `docs/ref/statusline-unified-spec.md` (the full spec, §8.3b is the generator contract), `docs/arch/usage-claudecode.md` (the `aki-rlcache` block, which this app's quota monitoring depends on and the user cannot switch off).

## The script is the template

`src-tauri/src/statusline-unified.sh` is not a copy of what the generator emits - it *is* what the generator emits. `statusline.rs` pulls it in with `include_str!` and rewrites exactly one region:

```
# >>> AKI-GENERATED-CONFIG >>>
   ... only variable assignments live here ...
# <<< AKI-GENERATED-CONFIG <<<
```

Every byte outside that region ships untouched. There is no second copy of the shell logic anywhere in the codebase, which is the point: the file people read, run by hand and debug is the same file Apply writes. The test `generated_defaults_match_template` generates from the UI's defaults and compares byte-for-byte against the checked-in file, so a drift of one character fails the build.

**Edit the body in that .sh file.** Editing generated shell inside Rust string literals is what produced three divergent scripts in 1.18.0.

The region holds six groups of variables and no logic at all:

| Group | Variables | Comes from |
|---|---|---|
| Enable | `EN_<key>` (18) | each field's checkbox, **dependency-resolved** |
| Color | `COLOR_<key>` (6) | the six real color pickers |
| Ladder | `THRESH_GREEN/YELLOW/ORANGE/RED` | the four threshold inputs, sorted ascending |
| Truncate | `TRUNC_ACCOUNT/USER/HOST/CWD/BRANCH` | the per-row scissors inputs |
| Zebra | `BG_ZEBRA_A/B`, `SEPARATE_BLOCKS` | the two shade swatches + the "separate" checkbox |
| Order | `BLOCK_ORDER` | the drag order of the rows, collapsed to block names |

## SSOT: the Vue component

`defaultLocalConfig()` in `ClaudeSettingModal.vue` is the single source of truth for every default. Rust defines none: there is no `default_config()` and no `get_default_statusline_config` command - both were deleted in Phase 2.2, along with the Vue call that used to overwrite the local defaults with them (which is how the customizer ended up showing colors the running script never used).

The defaults are duplicated exactly once, in the checked-in .sh, so the file stays runnable on its own - and `generated_defaults_match_template` exists to make that duplicate provably identical.

## Config shape

Stored in `localStorage` under `aki-statusline-config`, sent to Rust verbatim on Apply:

```
{
  version, separate,
  fields:     [{ key, enabled, color }],   // flat and ordered - the order IS the print order
  thresholds: { green, yellow, orange, red },
  trunc:      { account, user, host, cwd, branch },
  zebra:      { a, b },
}
```

`color` is honored only for keys in `COLOR_KEYS` (Rust) / `COLOR_EDITABLE` (Vue); every other field's color is computed from its value or is a fixed label color.

**No migration, ever.** A saved config whose `version` is not the current `CONFIG_VERSION` is discarded wholesale and the defaults take over. Translating old shapes forward is how a second, invisible source of truth gets in.

## Fields, groups, blocks

A **field** is one key that prints one piece of text. A **group** is a set of fields that read as one unit and move together as one draggable row. A **block** is what the script actually assembles and the zebra alternates over - one `g_<block>` shell variable each.

| Group / block | Members | Glued with |
|---|---|---|
| `identity` | `identity_user`, `identity_host` | `@` |
| `model` | `model`, `effort` | nothing - they read as one token (`Opus4.8med`) |
| `context` | `context` | - |
| `cache` | `cache`, `cache_pct`, `cache_tokens` | space |
| `quota` | `rate_limits_5h`, `rate_reset_5h`, `rate_limits_7d`, `rate_reset_7d` | space |
| `cwd`, `session`, `git_branch`, `ram` | one field each | - |

`block_of()` in Rust maps a field key to its block; `block_order()` walks the user's field order and emits each block once, at its first member's position. So a group can never be printed twice and dragging moves it as a unit. A block whose fields are all off simply renders empty and is skipped by the assembly loop - `BLOCK_ORDER` lists it either way, because *whether* something prints is the `EN_` flags' job, not the order list's.

`cache` sits directly after `context` on purpose: the two are read together ("how many tokens, and how much of that came from cache").

On the Vue side, the `rows` computed is a pure read projection of the persisted `cfg.fields` array (each declarative `GROUPS` entry collapsed into one draggable row, everything else rendered as a bare field) - `cfg.fields` stays the only stored order. `applyRowOrder()` writes a new drag order back through that same shape, reusing the existing field objects in place so `enabled`/`color` survive the move untouched. A group's `sep` follows one rule: `undefined` defaults to a space (matches `statusline.rs`), an explicit `''` means "glue the members together" - the check is `=== undefined`, not truthiness, so the empty string survives it. A non-space separator renders white, like a label, since it is punctuation the user reads.

## Gated fieldset (non-destructive master switch)

`cache` gates `cache_pct` / `cache_tokens`; `rate_limits_5h` gates `rate_reset_5h`; `model` gates `effort`. The rule, which matches HTML's `<fieldset disabled>`:

**Turning a gate off must not write `false` into its children.** It only makes them unreachable. Turning it back on restores exactly what the user had. Writing into the children destroys their choices, and that is the bug this pattern exists to prevent.

Declared once, in `DEPENDS`:

- Vue reads it in `fieldActive()` (what the preview and the checkboxes ask - never raw `enabled`) and `controlBlocked()` (what greys a control out).
- Rust mirrors the same table and resolves it into the generated flags: a child whose parent is off arrives as `EN_child=0`. No shell gate re-checks a parent, and the stored config is never mutated.

`fieldActive()` walks the chain, not just the field's own `enabled`: checking `enabled` alone would let a reset ETA print with no window to reset, or an effort level print with no model name in front of it.

`rate_reset_5h` / `rate_reset_7d` are modifiers, not blocks: they add the ETA to another field's output and never print anything of their own.

## The pinned `cli_tag` cluster

`cli_tag` prints a two-letter badge on a light plate - `CC` in Claude orange (`1;38;5;208`), `AG` in royal blue (`1;38;5;33`) on background `48;5;255` - immediately followed by the account name on a slightly darker plate (`48;5;252`). One glance says which CLI and which account produced the line when both write to the same terminal.

It is pinned first and has no drag handle. The pin lives in the Vue layer (`rows` excludes it from the draggable projection, `applyRowOrder()` re-prepends it, `loadCfg()` forces it and `account` back to the front); the script simply prints it before the loop. A badge that can drift into the middle of the line defeats its own purpose.

The cluster is never padded even when "separate" is on - the account name has to stay glued to its badge - and it is not part of the zebra alternation, since it paints its own background.

## Zebra background, not a separator

Blocks are separated by an alternating background rather than a `|` glyph: two shades of the 256-color **greyscale** ramp, `BG_ZEBRA_A` and `BG_ZEBRA_B`, applied per block. Grey has no hue, so it can never clash in hue with a color the user picked for the text; only brightness has to be judged, which keeps the check one-dimensional instead of "every foreground × every background". The picker is therefore restricted to `16` and `232..255`, and Rust clamps into that range.

`SEPARATE_BLOCKS` ("separate", default on) pads each block with one space on each side so the shade bands read as separate plates. Off, blocks butt directly together. In the live preview the padding is a **non-breaking** space: an ordinary leading/trailing space inside an `inline-block` is collapsed away by HTML layout, which once made the checkbox look like it did nothing.

## The dynamic-color ladder

Five tiers. `calm` is everything below the `green` threshold - it has no threshold of its own, which is why it is named for its role rather than a hue. Defaults are uneven on purpose: a wide calm band at the bottom, narrower urgent ones at the top, so the range that matters gets the resolution.

| Tier | Default | ANSI | Hex | Meaning |
|---|---|---|---|---|
| calm (aqua) | < 20% | `01;38;5;86` | `#5FFFD7` | plenty left |
| green | 20-50% | `01;32` | `#00FF00` | comfortable |
| yellow | 51-74% | `01;33` | `#FFFF00` | worth noticing |
| orange | 75-89% | `01;38;5;208` | `#FF8700` | getting tight |
| red | ≥ 90% | `01;31` | `#FF0000` | act now |

`color_for_pct()` in the script and `tierHex()` in the Vue preview implement the same ladder against the same stored thresholds. `sanitized_thresholds()` clamps and sorts before emitting, so typing the tiers out of order still yields a monotonic ladder instead of an unreachable tier.

**One colour table, three consumers (1.19.0).** Until 1.19.0 the app drew the ladder with Tailwind hexes while the script printed ANSI codes, so the swatch in the modal and the line in the terminal disagreed at *every* tier - the bottom one visibly, because bold blue (`01;34`) is nearly unreadable on a dark background. Both sides now derive from `src/utils/statuslineColors.js`, where each colour is one `{ key, ansi, hex }` record and `hex` is that ANSI code's real xterm rendering rather than an approximation. `statusline.rs` (`ansi_for()`) and the script's `BOLD_*` block are mirrors of it - shell and Rust cannot import JS, so the JS file changes first. Every swatch in the dynamic-colour area carries the code in its `title` (e.g. `aqua - ANSI 01;38;5;86 (#5FFFD7)`) so the app can be checked against the terminal instead of trusted.

Two values are not percentages and are mapped onto the ladder before coloring:

- **context tokens** - scaled against a fixed **200k**, not the model's window size. Quality starts degrading around that mark whatever the advertised window is, so that is the number worth warning about. The percentage itself is not printed; the token count is simply colored.
- **session cost** - scaled against `COST_FULL_USD` (30), mirrored in the Vue preview. It is a denominator, not a tier, so it is not exposed in the customizer.

Two readings are deliberately **off** the ladder and stay static grey: the cache hit rate (a high value is good news and must not shout in red) and RAM (whole-machine context, not something to escalate about mid-session).

Wherever a field's color is computed rather than chosen, the row shows the "Dynamic color" note instead of a picker.

## Color doctrine

| Role | Color | Fields |
|---|---|---|
| Labels / punctuation | white | the `ctx`, `5h:`, `7d:`, `ss`, `↬`, `⚅` prefixes - structural, not a value |
| Ordinary information | cyan | `model` |
| Where am I / which machine | white / magenta | `identity_user`, `identity_host` (white), `cwd` (magenta) |
| Supporting detail | grey | `account`, `effort`, ETAs, session duration, cache and RAM readings |
| Value that needs attention | dynamic | `context` tokens, `rate_limits_5h/7d`, session cost - color follows the value |
| Git / metadata | magenta | `git_branch` |

**Rule**: white = label, cyan = info, grey = qualifier/detail, dynamic = must-notice.

Only six fields have a real picker - `COLOR_KEYS` (Rust) / `COLOR_EDITABLE` (Vue) / the `COLOR_*` block in the template must name the same six: `identity_user`, `identity_host`, `cwd`, `model`, `git_branch`, `account`. A Rust test walks the template for every `COLOR_`/`EN_` it reads and fails if any is not generated, and vice versa. That check exists because `COLOR_cwd` once shipped declared-but-never-read: the picker was on screen, changed the generated script, and changed nothing on the terminal.

## What each field prints

Rows carry `parts` chips naming the pieces a field prints, in print order, because a label alone does not say what will appear or how a number is derived:

| Field | Prints | Note |
|---|---|---|
| `context` | `ctx` · tokens · `/max` | tokens = the window now, `current_usage` input + cache creation + cache read + output, falling back to `total_input_tokens + total_output_tokens` when that is 0; the session totals only grow, so they read wrong after `/compact`. No `%` - see the ladder section |
| `cache_pct` | `↬` · `NN%` | `cache_read / (read + creation + input)`, static grey |
| `cache_tokens` | read count, `fmt_k`-formatted | grey, no `/total`; off by default |
| `rate_limits_5h/7d` | `5h:`/`7d:` · `NN%` · ETA | ETA only if the matching `rate_reset_*` is on |
| `session` | duration · `+added/-removed` · cost | cost is ladder-colored; the `+`/`-` counts are bold green/red (fixed) so they read at small sizes |
| `model` · `effort` | name · effort word, glued (`Opus5.5med`) | name: the trailing `(...)` and the vendor word dropped; an Orchestrator keeps its variant (`Orchestrator (Neon)` → `OrchNeon`). Effort: the payload's effort field, else the name's trailing `(...)` only when it is `minimal`, `low`, `medium`, `high`, `xhigh` or `max` (`medium` prints `med`), so `(Neon)` and `(1M context)` print none |
| `ram` | `⚅` · `NN%` | macOS: app + wired + compressor pages over installed memory (§ RAM reading); Linux: `/proc/meminfo`; shared for 15 s through `.aki-ram-cache` (§ Process budget) |

`fmt_k` rounds to whole units - `126k`, `250k`, `1M`, never `125.2k` or `1.0M`.

The `Cache` and `id` **master checkboxes** are one-way controls: clicking one force-sets its members, but its own checked state is never derived from them, so toggling a member individually leaves the master exactly as it was (`isMasterChecked()`/`toggleMaster()`). It reads as "which button decided this", not "are both currently on". Note that `Cache` is a real stored gate field as well; `id` is UI-only.

## Truncate widths

Per-field, because the widths are not interchangeable: a directory or branch name needs more room before it stops being recognisable than a user name does.

| Field | Variable | Default | Range |
|---|---|---|---|
| Account | `TRUNC_ACCOUNT` | 4 | 3..12 |
| User | `TRUNC_USER` | 5 | 3..12 |
| Host | `TRUNC_HOST` | 6 | 3..12 |
| CWD | `TRUNC_CWD` | 12 | 3..**15** |
| Git branch | `TRUNC_BRANCH` | 10 | 3..**15** |

The script clamps these itself, so a bad generated value degrades instead of rendering garbage; the generator does not duplicate the clamp. **Account strips the domain first** (`${email%%@*}`), then truncates - AGY sends a full address, so a raw 4-character cut of `lva@akitao.com` would print the useless `lva@`.

`TRUNC_MIN`/`TRUNC_MAX` (3..12) are a contract shared by the UI, the generator and the script's own clamp: below 3 a name stops being recognisable, above 12 a single field can eat a narrow terminal's whole line.

## Account resolution

Neither CLI puts an email in its statusline payload reliably, so each has its own source when the `account` field is on. The two branches are **mutually exclusive, not sequential**: on a machine with both CLIs, trying them in order would show the other CLI's account.

| CLI | Payload keys tried | Own source |
|---|---|---|
| CC | `.account.email`, `.user.email`, `.email` | `claude auth status` → `.email`, overriding the payload; cached `AUTH_TTL_S` (15 s) in `<config dir>/auth-cache-<slot>.json` |
| AGY | same | `~/.gemini/google_accounts.json` → `.active` (an object, not an array), only when the payload has none |

In practice AGY does send an email in the payload, so its disk file is only a backstop; Claude Code genuinely depends on its source.

CC never reads `~/.claude.json`'s `oauthAccount` for the tag: the CLI flushes that file on its own schedule, so with two `claude` processes logged into different accounts in one config dir (`docs/ref/multiple-account-config-dir.md`) the last flusher wins and a switch reverts on the next render. `claude auth status` reads the live credential state and does not write that file. A spawn costs ~200-300 ms per prompt, so the result is cached per login slot: `default` when `CLAUDE_CONFIG_DIR` is unset, else the first 8 hex chars of its sha256, the same suffix Claude Code puts on its Keychain item. One config dir can hold two logins (unset vs. set to the same path), so one shared cache would hand one session the other's email.

## Process budget

AGY SIGKILLs a statusline that runs past 5 s, and a loaded Mac pushed the old script (22-28 child processes, 464-880 ms per run when measured 2026-11-20) over that line. Each turn now spawns as few processes as it can, ~90-110 ms per run:

| Cost | Where it went |
|---|---|
| Payload reads (jq, sed, tr, basename) | One `jq` pass in `aki-agquota` emits every field the render reads as `@sh`-quoted assignments for one `eval`. The program sits in a variable: written straight into `"$(...)"`, bash 3.2 brace-expands a regex like `{2,}` inside it. |
| Cache file reads in `aki-rlcache` | `eval` of `jq -r '@sh …'` instead of a heredoc or here-string, which bash 3.2 backs with a temp file in `/tmp`. |
| Formatting (awk, sed, tr) | Shell functions that set a variable (`fmt_k`, `fmt_dur`, `fmt_eta`, `set_pct_color`, `quota_block`) instead of `$(...)` subshells. |
| Identity, branch, elapsed time | `$USER`, `$HOSTNAME`, `.git/HEAD` and pure-bash parsing of `ps -o etime=`, each with the old command as fallback. |
| RAM probe (`vm_stat` on macOS) | Cached `RAM_CACHE_TTL_S` (15 s) in `.aki-ram-cache` beside the CLI's config; the session that finds it expired restamps it before probing, so sessions rendering in the same second reuse the old reading. One spawn per refresh; `hw.memsize` is a second spawn only on a host's first run (§ RAM reading). |
| Quota frame write | Only when the quota changed or the last write is 5 min old (`aki-agquota`, § Quota routing). |

## RAM reading

macOS prints `(Anonymous pages - Pages purgeable + Pages wired down + Pages occupied by compressor) × page size / hw.memsize`, the memory Activity Monitor calls Memory Used. The page size is read from `vm_stat`'s header (16384 on Apple Silicon). The app part is clamped at 0 and the result at 100%. Anonymous pages are memory no file backs, so growing file cache (`Pages active` rising with `File-backed pages`) leaves the reading alone, and anonymous memory that has gone inactive still counts; purgeable pages are memory the kernel gives back on demand and do not count. `memory_pressure`'s "System-wide memory free percentage" is the kernel's reclaimable headroom, not held memory: on a 16 GB Mac that lagged hard (active 4.14 GB, wired 3.04 GB, compressor 3.21 GB, swap 2.37 of 4 GB) it said 59% free, so a line built on it showed 41%. A missing row or a non-numeric value leaves the reading empty, never a guess: the cell shows what the probe of an expired line returned, and a probe that returned nothing removes the cache line, so the next render probes again instead of showing the old number. The choice among the candidate formulas, with live readings: `docs/research/statusline-macos-ram-metric.md`.

`hw.memsize` never changes, so it rides as the third field of the cache line (`<epoch> <pct> <bytes>`) and `sysctl` runs once per host; an older two-field line reads as no size and is rewritten. Linux keeps `MemTotal - MemAvailable` and its two-field line.

Swap and compressor stay out of the line: the compressor is already inside the percentage, and a swap reading needs one more spawn per refresh plus a new glyph or toggle in an already dense line. Reopen if the percentage alone does not make a lagging machine legible.

The RAM code sits outside both marker blocks, so `aki-rlcache` v12 carries no text change; it was bumped so the launch pass rewrites Claude Code hosts and delivers this reading without an Apply. An AGY host takes it on Apply and shows an outdated tag until then (§ Rollout to hosts).

## Runtime PATH

A build launched from Finder or the Dock holds only `/usr/bin:/bin:/usr/sbin:/sbin`, and macOS < 15 has no `/usr/bin/jq`, so a `jq` in `/usr/local/bin` or `~/.local/bin` is invisible there. Two seeds, both macOS only (`CLAUDE.md` § Subprocess PATH-resolution race):

- **The app's local shell.** `remote_shell::spawn_shell` builds its local `sh` with `system::create_command`, which prepends `/opt/homebrew/bin:/usr/local/bin:$HOME/.local/bin` (`macos_cli_path`). That covers Apply, the probe, the AGY allowlist and the usage provisioning. Pinned by `macos_cli_path_seeds_install_dirs_ahead_of_a_launchservices_path` and `a_local_shell_sees_the_macos_install_dirs_in_both_modes`.
- **The script.** It appends the same three dirs after `input=$(cat)`, so a `jq` or `claude` the caller's PATH already resolves is never shadowed. It sits outside both marker blocks.

Only a macOS < 15 machine without `/usr/bin/jq` shows the original failure end to end; on 15+ the system `jq` hides it.

## Quota cache (`aki-rlcache`, CC only) - DESIGN LOCK

Claude Code sends `rate_limits` only on some turns, so the script persists it to `~/.claude/rate-limits/<email>.json`, one file per account, and merges it back on turns that omit it. A session reads and writes only its own account's file, so two accounts taking turns on one machine never overwrite each other's numbers (`docs/arch/usage-claudecode.md` § Nhiều account trên một máy). AGY carries its quota in `.quota` every turn and has nothing to persist, so the whole block is skipped when `CLI=AG` - an AGY run must neither read nor write Claude Code's cache file.

Four rules are **not optional** and are marked with a `DESIGN LOCK` comment in the `# aki-rlcache` block:

1. **Expiry** - an entry whose `resets_at` has already passed is dropped, not displayed. `resets_at: 0` means "unknown", not "expired", and is kept.
2. **Account scope** - the file is named by the email `claude auth status` returns for this session, and records the `org_id` that wrote it; a file whose `org_id` differs from the session's is discarded rather than displayed (either side empty counts as a match). Email alone is not an account identity: an account deleted and recreated under the same address gets a new org and a new plan.
3. **Staleness** - every entry the live payload sends is stamped `seen_at`; one unseen for 6 h is dropped, so a tier a plan change stopped sending ages out instead of living on through its `resets_at`.
4. **Newest reading wins inside a window** (v9) - sessions of one account share the file and each renders its own last payload, so an idle session still holding 83% used to overwrite another's 100% (last writer wins), and keeping the larger number instead (v8) pinned the old reading after a mid-window usage reset, which lowers `used_percentage` without moving `resets_at`. Each live entry is stamped `fresh_at`, the mtime of the payload's `transcript_path`: a session writes its transcript on every turn, so the mtime dates its reading. An entry whose positive `resets_at` equals the cached one takes the payload when its `fresh_at` is at least the cached one (a cache without `fresh_at` counts as 0) and keeps the cached reading otherwise; a payload with no readable transcript keeps the larger `used_percentage`. A different `resets_at` is a new window and takes the payload as sent. `resets_at: 0` is unknown, so it is never compared. Known gap: a local command (`/usage`, `/status`) in an idle session writes its transcript without fetching quota, so that session's older reading shows until any session's next turn. Pinned by `cc_session_active_after_the_cache_lowers_usage_inside_one_window`, `cc_session_idle_since_before_the_cache_cannot_change_its_reading`, `cc_stale_session_cannot_lower_usage_inside_one_window` (undated payload) and `cc_new_window_replaces_the_previous_windows_usage`.

Nothing surviving the gates → the file is removed. The header's `# aki-rlcache vN` is parsed by `scripts/provision-claudecode.sh` to retire an older stacked block, so it stays at the start of that comment line.

Bump N on any change inside the block, a fix included: the launch pass rewrites only a hook whose N is lower than the template's (§ Rollout to hosts), so an unbumped fix never reaches a host that already runs the block. v7 reads the auth-cache mtime with `stat -c %Y` first and `stat -f %m` second: GNU `stat -f` succeeds with `--file-system` output while BSD `stat` rejects `-c` cleanly, so the BSD-first order of v6 never wrote the per-account cache on a Linux host. A non-numeric mtime no longer aborts the render. v10 picks `stat` by `$OSTYPE` and reads the account, the transcript and the cache file each in one `eval` (§ Process budget). A test pins each marker's version to a hash of its block, so an edit inside a marker-covered block without a bump fails `cargo test`.

Without these, a field that landed in the cache once lived there forever, because the merge only adds/overwrites keys present in the live payload and never drops absent ones. That shipped in every release from 1.10.0 through 1.17.0 and produced a phantom `7d 45%` for an account with no weekly limit at all. Background: `docs/plan/done/1.18.0-statusline-apply-correctness.md` §P0-5.

The block also validates the cache with `jq -e` before reading (a corrupt file used to blank the whole line), merges instead of replacing (a 5h-only payload no longer erases 7d), and writes via tmp+rename.

`scripts/get-claudecode-usage.sh` (the reader, polled ~30s per host) mirrors the expiry and account gates at read time, independent of the writer above - it protects the app even when a host is still running an older statusline hook that never got the v4 write-side fix. A foreign-account cache or an already-past `resets_at` entry is dropped before the JSON reaches stdout; a legacy cache with no `account` field is kept, not dropped (a host pending re-apply must not go blank). The reader never writes to or deletes the cache file - see `docs/arch/usage-claudecode.md` §3.

## Quota routing (AGY)

AGY splits its quota into two pools: Gemini (the group `/usage` lists the Gemini-family models and the Orchestrators in, `docs/ref/fact-antigravity-quota-tiers.md` F-AG3) and 3P (Claude/GPT models running inside AGY). The script picks the pool from the model name alone: it contains `gemini` or `orchestrator` → `gemini-5h`/`gemini-weekly`; it contains `claude` or `gpt` → `3p-5h`/`3p-weekly`; any other name has no pool and the quota cells stay blank rather than show another pool's number. There is nothing to configure, only a note on the quota row (`agy: pool follows the selected model (Gemini or Claude/GPT)`). Dropping the `3p-*` branch silently blanks the quota for anyone running Claude inside AGY. Which pool a Claude turn inside an Orchestrator run is charged to is not known (F-AG5), so an Orchestrator always reads the Gemini pool.

The same marker covers the plan-tier record that follows the routing (v2), the per-account quota frame (v3) and, since v4, the whole payload read (§ Process budget): each AGY turn's `.plan_tier` and `.quota` are kept per account for the usage probe (`docs/arch/usage-antigravity.md` § Plan tier, § Per-account quota cache). v4 rewrites a frame only when its quota changed or it is 5 min old, so a live session's frame never reaches the probe's 6 h cutoff. The routing block carries `# aki-agquota vN`; bump N whenever the routing or the tier record changes. An AGY script written by this app (it carries `# aki-rlcache`) whose marker is lower or missing probes as `ag_outdated`, so a host still on a v3 script, whose Argon branch reads a bucket AGY no longer sends, shows an outdated AGY tag instead of a blank quota. v5 routes by the name rules above and reads an effort from a name's trailing `(...)` only when it is an effort word; an AGY script on v4 sent every Orchestrator to the 3P pool and printed its variant as the effort.

The two CLIs also report reset time on **different scales**: Claude Code sends an absolute epoch (`.rate_limits.*.resets_at`), AGY a relative countdown (`.quota[*].reset_in_seconds`). The script normalises CC onto AGY's scale before formatting.

## Rollout to hosts

`check_statusline_status` (probe) and `apply_statusline_config` are both `async` commands whose work runs under `spawn_blocking`, with one thread per host - hosts do not wait on each other. Everything goes through `run_remote_script_bounded()` in `remote_shell.rs`, which adds two guarantees on top of the shared execution funnel:

- **5s local cap / 4s remote self-bound.** The remote shell wraps itself in `timeout`/`gtimeout`/a `perl -e alarm` fallback, so killing the local SSH client cannot leave an unbounded orphan process on the remote host.
- **No host lock.** Background traffic to a host (usage polling, git info) serializes on `host_lock()` inside `run_remote_shell()`; the bounded probe/Apply skip it, so a click never queues behind a poll that can hold the lock up to its 30 s cap. Each is already capped at 5 s, and different hosts stay fully parallel.

**One installer per selected target, never one concatenated script.** Under a single shared `set -e` a Claude Code failure aborted the run before the AGY half was attempted, and the user heard about neither; now each target gets its own verdict, the host's `ok` is their AND, and the message names which half landed. An empty selection is an error, never an implicit AGY. Each installer is self-contained (its own `set -e`) and ordered against half-applied states:
1. **Settings first.** `settings.json` is patched key-by-key with `jq` (everything else in the file survives) before the script is written: `jq` is the dependency a remote can lack, so such a host fails having changed nothing instead of holding a script no settings key points at.
2. **A timestamped backup on every apply** (`<file>.aki-bak-<unix_ts>`, not pruned). The old one-time `.aki-bak` guard backed up once ever, so every hand-edit after the first Apply was lost.
3. **Atomic script write**: a `mktemp` in the script's own directory, then `mv` over the target. `cat > "$FILE"` killed mid-write (4 s local cap, a dropped ssh) left a truncated script that `settings.json` already pointed at, so every CLI turn rendered nothing; a `/tmp` temp file would make `mv` a non-atomic cross-filesystem copy.

Host lists come from the frontend (and a companion), so every host is checked by `validate_remote_host` before a script is built: a host `ssh` would read as an option (`-oProxyCommand=…`) runs that command on this Mac. Apply reports a refused host as an error; the probe, which has no per-host error channel, shows it as unreachable.

The probe answers **per CLI** (`cc_present`/`cc_configured`, `ag_present`/`ag_configured`), and "configured" requires both halves - the script on disk *and* the settings key naming it. A host chip draws one tag per CLI it actually has: filled green = renders a line, hollow amber = the CLI is there with nothing wired up, or its script is older than this build's (`cc_outdated`: the `aki-rlcache` block; `ag_outdated`: the `aki-rlcache` block or the `aki-agquota` routing block, either one). A successful Apply turns the written targets' tags current without a second probe. A CLI the host does not have draws nothing, which is both the honest reading and the cheapest one in width.

Auto-repair stays Claude Code-only: a host with Claude Code but no statusline gets one written (the quota reading depends on that hook existing), and so does one whose `# aki-rlcache vN` is lower than the template's - a cache-format change otherwise never reaches a host that is already wired, and its usage keeps reading the old format with no visible sign. A script with no marker was not written by the app and is never rewritten. Two triggers, one generator (`apply_statusline_config` with the saved config): at app launch every host (this Mac plus each project's remote host, as projects load) is probed once per session and only an *outdated* hook is rewritten; opening the modal additionally installs where nothing is wired. The launch pass runs only in the host window of a release build: a dev build has its own saved config and would overwrite the owner's choices with defaults. A failed write raises a warning toast naming the host. AGY is never written without being asked: an outdated AGY tag waits for Apply. Decision record: `docs/research/statusline-hook-upgrade.md`. The repair decides from the Claude Code fields only, so its write must target `selectedTargets: ['cc']` explicitly - leaving it to the backend default once installed the AGY file instead, which left the CC probe failing again on every reopen.

## Verification

`src-tauri/src/statusline.rs` carries its tests as executable checks - the script is shell, which no compiler checks. Requires `bash` and `jq`. Add `-- --nocapture` to eyeball the rendered lines and their ANSI codes.

| Test | Asserts |
|---|---|
| `generated_defaults_match_template` | generating from the UI defaults reproduces the checked-in .sh byte-for-byte |
| `every_gate_the_template_reads_is_generated` | no `EN_`/`COLOR_` is read-but-never-written or written-but-never-read |
| `generated_script_is_valid_shell` | `bash -n` on the defaults **and** on an all-off config |
| `a_disabled_parent_switches_its_children_off` | the gated-fieldset rule, including that the stored child state is not mutated |
| `block_order_follows_the_field_order` | dragging a row changes `BLOCK_ORDER` |
| `out_of_range_values_are_clamped_not_defaulted` | zebra shades clamp into the neutral ramp; an inverted ladder is sorted |
| `renders_a_line`, `agy_renders_a_line` | a realistic payload renders; `$0` decides CC vs AG; AGY's fractions are not negative |
| `the_vendor_word_leaves_no_stray_punctuation_behind` | dropping "claude"/"gemini" out of a raw id leaves no orphaned separator (`gemini-2.5-flash` → `2.5-flash`) |
| `agy_never_touches_the_claude_rate_limit_cache` | the `CLI=AG` skip, verified against the file on disk |
| `cc_account_falls_back_to_claude_json`, `agy_account_falls_back_to_google_accounts_object` | the disk fallbacks above, including domain-stripping |
| `cc_rate_limits_survive_a_payload_that_omits_them`, `cc_rate_limits_merge_instead_of_overwrite` | the cache restores and merges rather than replaces |
| `cc_drops_a_cached_quota_whose_reset_has_passed`, `cc_ignores_a_cache_written_by_another_account`, `cc_drops_a_cache_from_a_recreated_account` | the expiry and account DESIGN LOCK rules; another account's file is left byte-identical |
| `cc_config_dir_slot_picks_its_own_account` | a session with `CLAUDE_CONFIG_DIR` set reads its own slot's account, not the unset slot's, in the same config dir |
| `cc_survives_a_corrupt_rate_limits_cache` | a corrupt cache does not blank the line |
| `agy_reset_eta_includes_minutes`, `a_disabled_reset_hides_only_the_eta` | `5400s → 1h30m`, and switching the ETA off leaves the reading itself |
| `no_target_selected_is_an_error_not_a_silent_agy_write`, `both_targets_receive_the_same_body` | empty "Apply to" is an error; the two paths get one identical script |
| `the_ui_payload_reproduces_the_template` | the customizer's **actual JSON** (not a Rust fixture) deserializes and rebuilds the checked-in script byte-for-byte |
| `a_field_the_backend_does_not_know_is_ignored_not_fatal`, `a_missing_section_is_rejected_rather_than_silently_defaulted` | a newer UI's extra keys are harmless; a half-written payload fails the Apply instead of being silently completed |
| `every_toggle_flips_its_own_output_and_nothing_else` | all 18 gates, flipped one at a time against one payload: the text each owns appears exactly while its switch is on, and flipping it changes the line. Off-by-default rows are driven the other way round, and a guard fails the test if a gate is added to the template without a row here |
| `macos_ram_is_the_app_wired_and_compressed_pages_over_installed_memory_and_reads_the_size_once` | stubbed `vm_stat`/`sysctl` under `OSTYPE=darwin22`: (300000 - 40000) + 190000 + 180000 pages of 16384 bytes over 16 GiB renders `⚅60%`; the size lands in the cache line and an expired line that holds it is not re-read |
| `macos_ram_reads_only_the_anonymous_purgeable_wired_and_compressor_rows` | more active and file-backed pages, or more inactive pages with the same anonymous count, leave `⚅60%`; purgeable above anonymous clamps the app part to 0 (`⚅35%`); a missing `Anonymous pages` or `Pages purgeable` row blanks the cell and removes the expired cache line it was seeded over |
| `agy_model_name_picks_the_quota_pool_the_model_text_and_the_effort` | payloads captured from agy 1.6.1: Orchestrator (Neon/Carbon) read the Gemini pool and print `OrchNeon`/`OrchCarbon` with no effort; Helium, Argon and Claude keep their pool, text and effort (regression guards); a name with no pool shows no quota |
| `the_probe_flags_an_older_hook_as_outdated_per_cli` | an AGY script is outdated when either marker is older, not only the routing one; a script without the `aki-rlcache` marker never is |
| `a_marker_block_edit_bumps_its_version` | each marker's version is pinned to a hash of its block, so an edit without a bump fails |
| `the_numeric_and_color_settings_reach_the_rendered_line`, `dragging_a_row_reorders_the_rendered_line` | truncate widths, color pickers, zebra shades, the separate toggle, the ladder thresholds and the drag order all land in the escape codes |

### Running the tests

```bash
npm run test:statusline              # all of the above
npm run test:statusline -- toggle    # filter by test name
```

Plain `cargo test` on the real crate — no harness, no extra files; the whole suite is `#[cfg(test)]` inside `statusline.rs`. It is the automated replacement for ticking every switch in the modal, pressing Apply and reading the written file by hand — the loop that let the dead CWD color picker ship. Needs a machine that can build the crate, i.e. the Mac.

Full write-up, including what the suite cannot prove: `docs/research/statusline-generator-test-suite.md`.

Worth the setup: it is the layer that catches what a formatter cannot. A lifetime-elision error and a jq expression that aborted on a string `.model` — blanking the entire statusline — both survived a `rustfmt` pass and were caught the first time these tests ran.

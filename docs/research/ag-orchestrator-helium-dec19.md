# agy 1.6.1: Orchestrator and Helium model names, quota pools and the statusline

Status: amended 2026-12-19

## 1. Start time

2026-12-19 (Vietnam time, UTC+7): the payloads and `agy` outputs were captured on the Mac that day, this record was written at 18:42.

## 2. Initial purpose

The statusline script (`src-tauri/src/statusline-unified.sh`, block `aki-agquota` v4) routes the quota pool by one rule: a model name containing `gemini` reads the Gemini pool, every other name the 3P pool. On agy 1.6.1 the default models no longer fit it, so the question was what agy actually sends and which pool each model spends. Constraints: no prompt may be sent (no paid quota spent), one paid account, and no account address may be written down.

Symptoms on record before this research: `Orchestrator (Neon)` reads the 3P pool and prints the effort `neon`; a Claude Code name such as `Sonnet 5 (1M context)` with no effort field prints the effort `1m context`.

## 3. Strategy

1. Capture the statusline stdin of agy 1.6.1 opened without a prompt, once per model, with a session-only `--settings` pointing `statusLine` at a script that saves its stdin.
2. Read agy's own account of which model spends which pool: `agy -p "/usage" --output-format json` and `agy models`.
3. Read the vendor's model, plan and changelog pages for what each model is for and who gets it.
4. Probe what `agy --model <id>` does with an id `agy models` does not list.

## 4. Checklist

- [x] Capture the Orchestrator (Neon) and (Carbon) payloads, and (Neon) again with its planner set to Claude Opus 5.5.
- [x] Capture the Gemini Helium and Gemini Hydrogen payloads.
- [x] Read `/usage` groups and `agy models`.
- [x] Read the vendor pages.
- [x] Probe `--model` with an unlisted id.
- [ ] Which pool a Claude turn of an Orchestrator is charged to: no source answers it (R8).

## 5. Result

### R1. `/usage` groups (agy 1.6.1, 2026-12-19, one paid account)

`agy -p "/usage" --output-format json`: `Gemini Models` = Gemini Neon, Carbon, Helium, Hydrogen, Orchestrator (Neon), Orchestrator (Carbon). `Claude and GPT models` = Claude Opus 5.5, Claude Sonnet 5.5. Both groups carry a weekly and a 5h bucket. Carbon is listed on an account that reports a paid plan, so Carbon is not Ultra-only.

### R2. `agy models` (agy 1.6.1, 2026-12-19)

`gemini-4-neon-{low,medium,high,xhigh}`, `gemini-4-carbon-{low,medium,high}`, `gemini-helium-{low,medium,high,xhigh}`, `gemini-4-hydrogen-{low,medium,high,xhigh}`, `gemini-pro-orchestrator-neon`, `gemini-pro-orchestrator` (label `Orchestrator (Carbon)`), `claude-opus-5-5-{low,medium,high}`, `claude-sonnet-5-5-{low,medium,high}`. No Argon, no Gemini 3.8 Flash, no GPT-OSS.

### R3. Orchestrator payload

The statusline stdin carries `"model":{"id":"Orchestrator (Neon)","display_name":"Orchestrator (Neon)"}` (also `Orchestrator (Carbon)`) and no effort field. Setting the Orchestrator's planner to Claude Opus 5.5 changes nothing in the text: the payload says the same `Orchestrator (Neon)`, so the planner model is not visible in it. The parenthesis names the Orchestrator's variant, not an effort.

### R4. Helium and Hydrogen payload

`"model":{"id":"Gemini Helium (High)","display_name":"Gemini Helium (High)","effort":"high"}`; Hydrogen has the same shape. The effort is a field of the model object and the name repeats it in parentheses. Quota keys in the same payload: `gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`, each `{"remaining_fraction":N,"reset_time":"...","reset_in_seconds":N}`; a bucket never used has only `remaining_fraction`.

### R5. `--model` with an unlisted id: two surfaces, two behaviours

- **Interactive session** (opened without a prompt, read from the statusline payload): `agy --model <id>` with an id `agy models` does not list (`gemini-3.8-flash-high`, `no-such-model`) raises no error and runs the model saved in agy's `settings.json`. The payloads of R3 and R4 were captured the same way.
- **Print mode**: `agy --model gemini-3.8-flash-high --mode plan --output-format json -p /usage` exits 1 with `"status":"ERROR"`, `invalid model selection ... model gemini-3.8-flash-high is not recognized as a known model or custom model in settings`, 0 tokens. The error lists the accepted names as labels: "Gemini Neon (High)", "Gemini Carbon (High)", "Gemini Helium (High)", "Gemini Hydrogen (High)", "Orchestrator (Neon)", "Orchestrator (Carbon)", "Claude Opus 5.5 (High)", "Claude Sonnet 5.5 (High)" (the labels carry no `4`, unlike the `gemini-4-*` ids of R2).
- Both measured on the Mac, agy 1.6.1, 2026-12-19.

### R6. Vendor pages (https://antigravity.google/docs/models and https://antigravity.google/docs/plans, read 2026-12-19, no page date shown)

- Helium and Hydrogen: available on all plans. "Gemini Helium is available on all plans and is the default model for Free, Google AI Plus, and standard Google AI Pro trial accounts"; "Gemini Hydrogen also remains available on all plans" and is named "Gemini Hydrogen (default)" as executor in the Orchestrator table, with "Gemini Neon (default)" as planner. The Neon section says "It's the default model for new conversations if you haven't chosen a model" and names no plan. No page text states a previous default or the default on a paid plan.
- Neon, Carbon and Orchestrator: paid Google AI Pro (or a trial with eligible premium devices), Google AI Ultra, Enterprise; not Free or Plus.
- Argon and Gemini 3.8 Flash: Enterprise only.
- Claude Opus 5.5 and Claude Sonnet 5.5: paid (non-trial) Google AI Pro, Google AI Ultra, Enterprise.
- Refresh: Free and Plus are "refreshed weekly"; paid Pro and Ultra are refreshed every five hours until the weekly limit. Neon, Carbon, Helium and Hydrogen draw on "your shared Gemini quota".
- https://antigravity.google/changelog?tab=cli: Helium model launch December 18, 2026.

### R7. Not established: the charge of a Claude turn inside an Orchestrator

Which quota a Claude turn of an Orchestrator whose planner or executor is a Claude model uses is unknown: the payload does not say (R3) and no vendor page states it (R6). The only evidence is that `/usage` lists the Orchestrators inside `Gemini Models` (R1), which names the group the model is listed in, not the group each turn is charged to.

### R8. What the script must therefore do

- Pool by name: contains `gemini` or `orchestrator` → Gemini pool (R1 lists the Orchestrators there); contains `claude` or `gpt` → 3P pool; any other name → no pool, so the quota cells stay blank rather than show another pool's number (an unknown name on the 3P pool would be the wrong reading, and agy accepts custom models: R5's error says "known model or custom model in settings"). An Orchestrator with a Claude planner stays on the Gemini pool, which R7 leaves unverified.
- Effort from a name's trailing `(...)` only when it is an effort word (`minimal`, `low`, `medium`, `high`, `xhigh`, `max`), so `(Neon)`, `(1M context)`, `(Thinking)` and `(none)` print nothing.
- An Orchestrator keeps its variant in the model text: `Orchestrator (Neon)` → `OrchNeon`, `Orchestrator (Carbon)` → `OrchCarbon`; every other name drops the trailing `(...)` as before.

### Verification

R1 to R5 are runtime captures on the Mac with agy 1.6.1 and one paid account; R6 is the vendor text read on the date. The two failures were seen on the old script before the change: an Orchestrator read the 3P pool and `(Neon)` printed the effort `neon` (`Orchestratorneon`). The Helium, Argon and Claude cases of the table test `agy_model_name_picks_the_quota_pool_the_model_text_and_the_effort` in `src-tauri/src/statusline.rs` already passed on the old script: they are regression guards, not fixes. Not verified: R7; a live agy session running the new script (the tests render the script against recorded payloads, not through agy).

### Corroborating links

- [ag-argon-merged-into-gemini-pool.md](ag-argon-merged-into-gemini-pool.md): the agy 1.5.16 reading that Argon and the Orchestrators sit in `Gemini Models`.
- [ag-plan-badge-and-rule-violations.md](ag-plan-badge-and-rule-violations.md): the agy 1.4.8 payload and `/usage` reading.

## 6. Decision

**Action.** Implemented as block `aki-agquota` v5 of `src-tauri/src/statusline-unified.sh`, as R8 states. Landed in:
- [docs/ref/fact-antigravity-quota-tiers.md](../ref/fact-antigravity-quota-tiers.md): mapping table, F-AG2, F-AG3 and new F-AG5 to F-AG8 (this doc § R1 to R7).
- [docs/feat/statusline-customizer.md](../feat/statusline-customizer.md) § What each field prints, § Quota routing (AGY).
- [docs/ref/statusline-unified-spec.md](../ref/statusline-unified-spec.md) § 3 and § 5.

**Cross-references.** [docs/arch/usage-antigravity.md](../arch/usage-antigravity.md) § Per-account quota cache names the block version; the frame bodies it writes do not depend on the routed pool, so the probe's reading is unchanged. [docs/plan/done/statusline-macos-ram-activity-monitor.md](../plan/done/statusline-macos-ram-activity-monitor.md): its decision not to bump `aki-agquota` is amended, since this change forces v5.

**Reopen if** R7 gets an answer (a Claude-planner Orchestrator charged to the 3P pool would need the planner in the pool rule), or a later agy sends a model name that none of the four words match.

## Amendments

- 2026-12-19 · § R6: the Enterprise-only rows of the vendor's plan table are Argon, Gemini 3.8 Flash, Gemini 3.7 Flash, Gemini 3.6 Flash and Gemini 3.1 Pro, each marked unavailable on Free, Google AI Plus, Google AI Pro and Google AI Ultra. https://antigravity.google/docs/business/models (read 2026-12-19) adds that "Gemini Argon and Gemini 3.8 Flash are available in the Google Cloud console and Gemini Platform API only". No page calls Flash deprecated or gives a removal date. Helium is on every plan, Enterprise included, so no plan needs Flash as its light model.

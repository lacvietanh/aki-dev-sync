# Fact: Google Antigravity Quota Tiers & Bucket Topology (Free vs Pro vs Ultra)

> updated 2026-12-19 · v1.39.0

Canonical external-world fact reference (`RULE-docs.md` §A6) for how Google Antigravity (`agy` CLI, Antigravity Desktop, and Antigravity IDE Language Server) structures quota pools, reset windows, and tier metadata across subscription tiers.

---

## 1. Tier Quota Window Matrix

Paid rows verified 2026-11-25 on `agy` 1.5.16 and re-read 2026-12-19 on `agy` 1.6.1, one paid account (F-AG2, F-AG3); Free row and the tier identity columns verified 2026-10-28 on `agy` / Language Server 1.4.8.

| Tier | `userTier.id` | `userTier.name` / `plan_tier` | `planInfo.planName` | `Gemini Models` Buckets | `Claude and GPT models` Buckets |
|---|---|---|---|---|---|
| **Free** (Individual Free) | *(omitted in `/usage`; `free-tier` on RPC: unverified (vendor string only))* | `Free` (or omitted): unverified (vendor string only) | `Free` / `Starter`: unverified (vendor string only) | **`gemini-weekly` only** (no `gemini-5h`) | **`3p-weekly` only** (no `3p-5h`) |
| **Pro** (Google AI Pro) | `g1-pro-tier` | `Google AI Pro` | `Pro` (`TEAMS_TIER_PRO`) | `gemini-5h` + `gemini-weekly` | `3p-5h` + `3p-weekly` |
| **Ultra** (Google AI Ultra) | `g1-ultra-tier`: unverified (vendor string only) | `Google AI Ultra`: unverified (vendor string only) | `Ultra`: unverified (vendor string only) | `gemini-5h` + `gemini-weekly` | `3p-5h` + `3p-weekly` |

### Quota Group to Model Mapping

| Quota Group (`/usage` `groups[].name`) | Bucket IDs | Models listed in the group by `/usage` (`agy` 1.6.1, 2026-12-19) | `agy models` CLI Model IDs (`agy` 1.6.1, 2026-12-19) |
|---|---|---|---|
| **Gemini Models** | `gemini-5h` *(paid)*, `gemini-weekly` | Gemini Neon, Carbon, Helium, Hydrogen, Orchestrator (Neon), Orchestrator (Carbon) | `gemini-4-neon-{low,medium,high,xhigh}`, `gemini-4-carbon-{low,medium,high}`, `gemini-helium-{low,medium,high,xhigh}`, `gemini-4-hydrogen-{low,medium,high,xhigh}`, `gemini-pro-orchestrator-neon`, `gemini-pro-orchestrator` (label `Orchestrator (Carbon)`) |
| **Claude and GPT models** | `3p-5h` *(paid)*, `3p-weekly` | Claude Opus 5.5, Claude Sonnet 5.5 | `claude-opus-5-5-{low,medium,high}`, `claude-sonnet-5-5-{low,medium,high}` |

---

## 2. Verified Claims & Evidence Trail (`docs.A6`)

### F-AG1. Antigravity Free tier uses Weekly-only quota (5-hour window removed)
- **Claim:** On the Free tier, Antigravity no longer enforces or emits 5-hour sliding buckets (`gemini-5h`, `3p-5h`). Both model groups (`Gemini Models` and `Claude and GPT models`) emit only a single `window: "weekly"` bucket (`gemini-weekly` and `3p-weekly`), and the global quota description omits all mention of a 5-hour limit: `"Within each group, models share a weekly limit. Quota is consumed proportionally to the cost of the tokens. Thus, limits will last longer with shorter tasks or using more cost-effective models. Your weekly limit is tied directly to your individual tier."`
- **Source:** Live `agy -p "/usage" --output-format json` output on `agy 1.4.8` (macOS, a Free account, read 2026-10-28).
- **Research origin:** [docs/research/ag-plan-badge-and-rule-violations.md](../research/ag-plan-badge-and-rule-violations.md) § 5.4 & § 5.5.

### F-AG2. Paid tiers carry two groups, each with a 5h and a weekly bucket
- **Claim:** On paid tiers (Pro and Ultra), `/usage` returns exactly 2 groups: `Gemini Models` (`gemini-weekly` + `gemini-5h`) and `Claude and GPT models` (`3p-weekly` + `3p-5h`). The separate weekly-only `Gemini 4 Argon` group (`gemini-argon-wtu-weekly`) no longer exists. Global description: `"Within each group, models share a weekly limit and a 5-hour limit. [...] while your weekly limit is tied directly to your individual tier."`
- **Source:** `~/.local/bin/agy -p "/usage" --output-format json` on `agy` 1.5.16 (read 2026-11-25) and again on `agy` 1.6.1 (read 2026-12-19, one paid account); per-account quota frames from 7 Pro and Ultra accounts (written 2026-11-24).
- **Research origin:** [docs/research/ag-argon-merged-into-gemini-pool.md](../research/ag-argon-merged-into-gemini-pool.md) § 5; [docs/research/ag-orchestrator-helium-dec19.md](../research/ag-orchestrator-helium-dec19.md) § R1.

### F-AG3. Gemini-family models and the Orchestrators are listed in the Gemini Models group
- **Claim:** `/usage` lists Gemini Neon, Carbon, Helium, Hydrogen, Orchestrator (Neon) and Orchestrator (Carbon) inside the `Gemini Models` group: the group a model is listed in, not what each turn is charged to. For Neon, Carbon, Helium and Hydrogen the vendor text in F-AG7 ("your shared Gemini quota") supports that they spend `gemini-5h` and `gemini-weekly`; for an Orchestrator nothing states it (F-AG5). `agy` 1.5.16 listed Argon and Orchestrator (Argon) there too; `agy` 1.6.1 offers no Argon model on the account read, and the vendor marks Argon Enterprise-only (F-AG7).
- **Source:** `Gemini Models` group in `agy -p "/usage" --output-format json`, `agy` 1.5.16 (read 2026-11-25) and `agy` 1.6.1 (read 2026-12-19).
- **Research origin:** [docs/research/ag-argon-merged-into-gemini-pool.md](../research/ag-argon-merged-into-gemini-pool.md) § 5; [docs/research/ag-orchestrator-helium-dec19.md](../research/ag-orchestrator-helium-dec19.md) § R1.

### F-AG4. Where Tier Identity (`userTier` / `plan_tier`) is exposed vs omitted
- **Claim:**
  1. **Language Server Connect RPC (`/GetUserStatus`):** Exposes `userStatus.userTier` (`{"id": "g1-pro-tier", "name": "Google AI Pro", "description": "Google AI Pro"}`) and `userStatus.planStatus.planInfo.planName` (`"Pro"`).
  2. **Interactive `agy` CLI statusline (`stdin` to `~/.gemini/antigravity-cli/statusline.sh`):** Exposes root field `"plan_tier": "Google AI Pro"` (`json:"plan_tier,omitempty"` in `agy` 1.4.8 binary) alongside `"email"` and `"quota"`. How this repo records and reads it: `docs/arch/usage-antigravity.md` § Plan tier.
  3. **Headless `agy -p "/usage" --output-format json`:** Omits `userTier` and `plan_tier` completely. Structurally, `/usage` bucket topology tells only free from paid (zero `5h` buckets $\rightarrow$ `Free`); Pro and Ultra return the same two groups. This repo does not infer a tier from it, and why: `docs/arch/usage-antigravity.md` § Plan tier.
- **Source:** `agy 1.4.8` binary symbol inspection (`strings ~/.local/bin/agy`), `agy models`, `/usage` JSON output, and `/GetUserStatus` RPC response (read 2026-10-28).
- **Research origin:** [docs/research/ag-plan-badge-and-rule-violations.md](../research/ag-plan-badge-and-rule-violations.md) § 5.1, § 5.4 & § 5.5.

### F-AG5. An Orchestrator sends the same model text whatever its planner is
- **Claim:** The `agy` statusline stdin carries `"model":{"id":"Orchestrator (Neon)","display_name":"Orchestrator (Neon)"}` (also `Orchestrator (Carbon)`) and no `effort` field; with the Orchestrator's planner set to Claude Opus 5.5 the text is unchanged, so the planner model is not in the payload and the parenthesis is a variant name, not an effort. **Not established:** which quota a Claude turn inside an Orchestrator run uses; neither the payload nor any vendor page states it.
- **Source:** statusline stdin captured on `agy` 1.6.1 opened without a prompt (macOS, 2026-12-19).
- **Research origin:** [docs/research/ag-orchestrator-helium-dec19.md](../research/ag-orchestrator-helium-dec19.md) § R3, § R7.

### F-AG6. Helium and Hydrogen send an effort field, and the quota keys stay four
- **Claim:** Gemini Helium sends `"model":{"id":"Gemini Helium (High)","display_name":"Gemini Helium (High)","effort":"high"}`; Hydrogen has the same shape. The quota keys are `gemini-5h`, `gemini-weekly`, `3p-5h`, `3p-weekly`, each `{"remaining_fraction":N,"reset_time":"...","reset_in_seconds":N}`; a bucket never used has only `remaining_fraction`.
- **Source:** statusline stdin captured on `agy` 1.6.1 opened without a prompt (macOS, 2026-12-19).
- **Research origin:** [docs/research/ag-orchestrator-helium-dec19.md](../research/ag-orchestrator-helium-dec19.md) § R4.

### F-AG7. Which plans get which models, and how each plan refreshes (vendor text)
- **Claim:** Helium and Hydrogen are available on all plans; "Gemini Helium is available on all plans and is the default model for Free, Google AI Plus, and standard Google AI Pro trial accounts", "Gemini Hydrogen also remains available on all plans" and is named "Gemini Hydrogen (default)" as executor in the Orchestrator table, with "Gemini Neon (default)" as planner. The Neon section says "It's the default model for new conversations if you haven't chosen a model" and names no plan. No page text states a previous default or the default on a paid plan. Neon, Carbon and Orchestrator need paid Google AI Pro (or a trial with eligible premium devices), Google AI Ultra or Enterprise, not Free or Plus. Argon, the older Gemini 3.8, 3.7 and 3.6 Flash, and Gemini 3.1 Pro are Enterprise-only, and Argon and 3.8 Flash are available there "in the Google Cloud console and Gemini Platform API only". Claude Opus 5.5 and Sonnet 5.5 need paid (non-trial) Google AI Pro, Ultra or Enterprise. Free and Plus are "refreshed weekly"; paid Pro and Ultra are refreshed every five hours until the weekly limit; Neon, Carbon, Helium and Hydrogen draw on "your shared Gemini quota". The Helium model launch is dated December 18, 2026 in the CLI changelog.
- **Source:** https://antigravity.google/docs/models, https://antigravity.google/docs/plans and https://antigravity.google/docs/business/models (read 2026-12-19, no page date shown); https://antigravity.google/changelog?tab=cli (read 2026-12-19).
- **Research origin:** [docs/research/ag-orchestrator-helium-dec19.md](../research/ag-orchestrator-helium-dec19.md) § R6 and § Amendments.

### F-AG8. `agy --model` with an unlisted id: ignored when interactive, refused in print mode
- **Claim:** In an interactive session, `agy --model <id>` with an id `agy models` does not list (`gemini-3.8-flash-high`, `no-such-model`) raises no error and runs the model saved in agy's `settings.json`, so the model name in the statusline payload is the model that ran, never the id asked for. In print mode the same flag fails: `agy --model gemini-3.8-flash-high --mode plan --output-format json -p /usage` exits 1 with `"status":"ERROR"` and `invalid model selection ... is not recognized as a known model or custom model in settings`, 0 tokens; the error lists the accepted labels "Gemini Neon (High)", "Gemini Carbon (High)", "Gemini Helium (High)", "Gemini Hydrogen (High)", "Orchestrator (Neon)", "Orchestrator (Carbon)", "Claude Opus 5.5 (High)", "Claude Sonnet 5.5 (High)".
- **Source:** statusline stdin of an interactive `agy` 1.6.1 session opened without a prompt, and the print-mode command above (macOS, 2026-12-19).
- **Research origin:** [docs/research/ag-orchestrator-helium-dec19.md](../research/ag-orchestrator-helium-dec19.md) § R5.

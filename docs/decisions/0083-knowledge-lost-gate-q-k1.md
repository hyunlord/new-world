# ADR 0083 — KnowledgeLost gate counts used or unwarned losses (owner decision Q-K1)

Date: 2026-11-26. Status: accepted (owner decision Q-K1, relayed by the planner, CONTENT1 Phase A round 6).

## Context
Step 44 (core_shadow feature smoke) failed CONTENT1 A on `KnowledgeLost` (pre-fix 7, ceiling 2 * BASE + 2 = 2). Round-6 diagnosis
(content1/A6-KNOWLEDGELOST.md): after the causal fixes (practice-based discovery, warning card for one or two holders without recent use)
the remaining losses are knowledge the village never puts to work — migrant-brought techniques, crop nodes that gate only seed saving,
techniques discovered once and never practised. Every unused entry fades within 9-24 game days (decay rule M4, 1.5-4 seasons), and the
player sees the warning card (alert `technique_at_risk`) days to weeks before; one teach order from the card prevents the loss
(D-CONTENT1-19 A/B replays).

## Decision
G1 causal crisis rule: a crisis must have a why-chain, a player-visible warning at least 3 sim days ahead and a usable lever. Step 44
therefore GATES (target 0):
1. losses of knowledge used in this village within the 16 days before the loss — gated work only: crafts of a gated recipe, a mark of a
   gated designation, a site of a gated blueprint (not discovery, telling or rehearsal stamps);
2. losses without the warning card shown for at least 3 days before (unwarned).
Losses of never-used knowledge warned at least 3 days ahead are REPORTED (seed, day, node, used flag, card lead), not gated.
The probe writes `m4.lost_gate` = `[day, node, used_within_16d, card_lead_days]` per loss and `m4.lost_gated_count`;
`tools/v8/read_gate_checks.py smoke_pair` applies this rule when the candidate's evidence carries `lost_gate` and keeps the previous
`2 * BASE + 2` ceiling for older evidence. No other gate step changes.

## Alternatives considered
- Keep counting every loss (2 * BASE + 2, or 0): blocks on realistic forgetting of knowledge nobody uses; rejected by the owner.
- Steward teaches automatically: reverses ADR 0058 (teaching is a player/card action); rejected (D-CONTENT1-16).
- Slower decay (option C): left open for a later owner decision.

## Consequences
- The gate no longer blocks on realistic forgetting of unused techniques, but still blocks any loss of knowledge in use and any loss the
  player could not see coming.
- Decay speed itself (option C) stays open; the decay-timescale review is in content1/A6-KNOWLEDGELOST.md (D-CONTENT1-21 §4a).

## Date
2026-11-26

## Source
- Owner decision Q-K1 (content1/OWNER-DECISION-QK1.md, 2026-11-26), CONTENT1 Phase A round 6 diagnosis (content1/A6-KNOWLEDGELOST.md).

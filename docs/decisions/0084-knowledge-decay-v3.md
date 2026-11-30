# ADR 0084 — Knowledge decay V3: exponential retention by technique class, entry margin, exact migrant spec

Date: 2026-12-01. Status: accepted (owner adopted decay V3, D-CONTENT1-35 (C); CONTENT1 A8).

## Context
The fixed rule (lose `decay[source]` ‰ per hour after six unused days) made unused techniques fade in 9–24 game days, faster
than a season, and produced losses of knowledge the village had only just stopped using (CX16: 11 losses in 16 seeds x 60 days).
Codex CX19/CX20 diagnosed the causes and compared three variants; CX21 checked long-run forgetting over 240 days.

## Decision
1. Retention: unused proficiency above the source floor decays exponentially from its last-use anchor (tick + proficiency):
   `floor + round((p0 - floor) * 2^(-dt/H))`. H by the technique's retention class (`knowledge.ron` `retention`):
   physical 233,280 ticks (162 days), cognitive 139,680 ticks (97 days); observed knowledge decays at half the half-life.
   Parameters in `data/colony/knowledge_retention.ron`.
2. Use: a completed gated job recovers 30 ‰ of the gap to full (`reinforce_work`); a rusty holder (below threshold, at least
   600 ‰ of it) may still work the craft at 70 % speed, one quality tier down, and gains 3x.
3. Entry margin: the first acquisition that reaches the full threshold T grants at least T + floor((1000 - T) / 10);
   observation is exempt.
4. Migrant contract: a joining migrant gets exactly the authored join spec (no entry margin); 451 stays 451.
5. Save: anchors are stored in the format-29 tail; older saves rebase current proficiency at load (`migrate_anchors`).

## Alternatives considered
- Keep the hourly linear rule (CX16): fast fade of recently used skills, 11 losses / 16 x 60 d.
- V1 (use stamps only): 61 losses; V2 (half-lives only): 6 losses, 6 Gate-44 losses. V3 (V2 + entry margin): 0 losses, 0 Gate-44.
- Apply the entry margin to migrants too: breaks the authored join spec (451 -> 460); rejected.

## Consequences
- 60 days: 0 knowledge losses (CX20). 240 days: forgetting still happens for long-unused techniques (2 losses, after >= 119 days
  unused; 4/8 seeds show long-unused fading), never within 48 days of use (CX21).
- Six time-bound fixtures moved to V3 timescales with their behavioural assertions kept (CX21 audit).

## Date
2026-12-01

## Source
- codex-x1/REPORT-CX20.md, REPORT-CX21.md; owner decision D-CONTENT1-35 (C); CONTENT1 A8 review request.

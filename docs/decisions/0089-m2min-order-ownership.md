# ADR 0089 — Persist player order ownership beside existing work

## Context
M2-MIN requires three replayable order families without duplicating jobs, resources,
needs or the command log. Format31 already has an archived genuine save.

## Decision
Append Command variants and a format32 resource tail. Build orders call existing template
placement; work zones mark matching existing resource targets. Food targets replace the
previous standing target. Validate parameters before physical mutation or ownership claims.
New colonies enable chieftain mode; legacy loads and baseline worlds do not.

Keep successfully ordered families independently of active orders. Filter new autonomous
planning/layout/fallback work by family, preserving existing projects and recorded pending
replay. Mode OFF suspends the filter without discarding ownership history.

Will reads HA as fear, existing fatigue quantized down to permille, skill/MAX_LEVEL as fit,
and deficit below authored neutral mood as discontent. Duty/trust use authored fallbacks.
Danger is the maximum authored state risk among living predators within species sight;
nonattacking predators count, dead/retreating animals and grazers do not. No tick system added.

## Alternatives considered
- Change legacy body fields: rejected because it breaks format31 bincode layout.
- Treat mood500 as 50% discontent: rejected because the component defines it as neutral.
- Disable all stewardship: rejected because unrelated support must continue.

## Consequences
This checkpoint persists intent and ownership but does not yet enforce worker counts,
priority, food assignment, return/expiry or W admission. UI/remedies and playable acceptance
must follow. No final gate, performance budget or gameplay completion is claimed.

## Date
2026-12-18

## Source
Owner M2-MIN brief, sections 2.1–2.3 and 2.6, in art-img-data/v5m2/BRIEF_M2MIN.md.

# ADR 0093 — Public refusals use existing mood and chronicle state

## Context
M2-MIN requires public refusals to affect nearby witnesses and notify the village.
Held decisions already persist the previous band; Mood supplies normalized discontent.
The first hourly MoodSystem pass runs at offset 7, after initial order admission.

## Decision
On first entry into Refuse for an order/person, initialize eligible mood components
using the existing age/base policy, then apply authored 50-permille discontent to
mood-bearing witnesses within eight Chebyshev tiles of the resident. Exclude the
speaker. Sort witnesses by AgentId. The same adapter maps current mood deficit,
adds the increment, saturates, and maps back; above-neutral mood becomes below
neutral. Ordinary mood recovery remains responsible for subsequent drift.

Append ChronicleKind::OrderRefused at code79, preserving old codes. Record actual W
and affected witness count; use the existing feed and recent-event toast with one
English/Korean Locale key. No UI evaluation or new bridge mutator is introduced.
Deduplicate from the persisted previous band, not the chronicle (write-only for
behavior). Input changes inside Refuse do not reapply; leaving and reentering does.

## Alternatives considered
- New refusal-history save fields: unnecessary, because held decisions survive loads.
- Subtract 50 mood points: wrong scale; neutral500 means 25 points equals 50-permille discontent.
- Filter only already-present Mood: misses adults before the first hourly pass.

## Consequences
No save layout change or dependency. Effects intentionally change ordered colony
behavior; baseline and colonies without player refusals do not enter this path.
Young children without the mood mechanic are not affected. The event records W
and count; full order/person status and remedy UI are later work. Headless checks
do not demonstrate visual quality or the owner's playable acceptance sequence.

## Date
2026-12-19

## Source
`BRIEF_M2MIN.md` sections 2.3/2.5 (external milestone brief);
`runtime/jobs/obedience.rs`, `runtime/mood/mod.rs`, `colony_obedience.rs`.

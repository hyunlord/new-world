# ADR 0085 — Gate step 41: temporary relative rule until the GPU load is cut

Date: 2026-11-30. Status: accepted by the owner (D-CONTENT1-35 (A), clarified D-CONTENT1-36); temporary.

## Context
Strict step 41 (mux2_stall_receipt) fails intermittently on v8/main and on candidates alike: single 100–400 ms frames that
coincide with macOS WindowServer compositor stalls while the game saturates the GPU (content1/REPORT-DIAG41B.md).

## Decision
Until PERF2's GPU cuts land, step 41 is judged "not worse than v8/main": strict 41 runs on BASE (v8/main) and on the candidate,
interleaved in one lock window with GPU idle checked. Every candidate capture counts, including the gate's own in-lane capture;
BASE gets the same number of runs; the run count is fixed before the runs start, no reruns. PASS iff candidate fail count <= BASE
fail count, candidate worst frame <= max(BASE worst, 300 ms), and every candidate long frame (> 50 ms) matches a WindowServer gap.
All other gate steps stay strict. Gate thresholds in code are unchanged; the comparison is a separate evidence step.

## Alternatives considered
- Absolute strict bar: fails equal builds about 2/3 of the time on this shared Mac.
- Waive step 41: rejected by the owner.
- Frame cap 40 fps: shrank the stall (284 -> 61 ms) but did not remove it (DIAG41B).

## Consequences
The sample is small for a random stall hitting both builds 30–40 % of the time; gate 5 failed under this rule (3/7 vs 2/7).
End condition: when PERF2's GPU cuts land, step 41 returns to the absolute strict bar.

## Date
2026-11-30

## Source
- Owner decisions D-CONTENT1-35 (A), D-CONTENT1-36, D-CONTENT1-37; content1/REPORT-DIAG41B.md; gate-a7/gate-run5-s41cmp/VERDICT-FINAL.md.

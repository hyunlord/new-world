# ADR 0087: M2-MIN landing gate

Status: accepted by M2-MIN brief, 2026-12-18; execution validation pending.

The 51-step gate delays playable milestones. The owner requires a sequential,
fail-fast MacBook gate targeting 25 minutes, under the canonical mux2 lock.
`tools/v8/gate_lite.sh` reuses the current fixture environment, FAST step-5
profile and existing skip list, smoke_fast with daily sampling, the unchanged
M1b crash detector (8 seeds x 48 days), and gate steps 2/3/8/21. It records
per-step wall seconds and a total result in an external summary.tsv.

Landing requires gate_lite PASS plus planner video review. The full gate is a
nightly report; its failures become issues. This script does not publish or
schedule nightly jobs. Thresholds, crash BASE and fixture semantics are unchanged.
The supplied gate-config.json must bind the frozen candidate commit/tree;
gatelock.json must retain the existing pinned crash BASE. Use a fresh pass_dir
per attempt, with all mutable play fixtures and evidence inside the authorized
pass storage. Build caches are not proof: the actual checks must finish.

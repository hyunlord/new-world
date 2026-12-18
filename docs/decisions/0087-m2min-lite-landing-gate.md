# M2-MIN landing gate

## Context

The 51-step gate delays playable milestones. The M2-MIN brief requires a sequential,
fail-fast MacBook gate targeting 25 minutes, under the canonical mux2 lock.

## Decision

`tools/v8/gate_lite.sh` reuses the current fixture environment, FAST step-5
profile and existing skip list, smoke_fast with daily sampling, the unchanged
M1b crash detector (8 seeds x 48 days), and gate steps 2/3/8/21. It records
per-step wall seconds and a total result in an external summary.tsv, including
admission and preflight failures. Sentinel validation is part of each step result.

Landing requires gate_lite PASS plus planner video review. The full gate is a
nightly report; its failures become issues. This script does not publish or
schedule nightly jobs. Thresholds, crash BASE and fixture semantics are unchanged.

## Alternatives considered

- Retaining all 51 steps for each landing conflicts with the owner's playable-milestone goal.
- Adding test skips or changing detector coverage would weaken the required checks.
- Sharing writable caches with another checkout violates the M2-MIN write boundary.

## Consequences

The supplied gate-config.json binds the frozen candidate commit/tree;
gatelock.json retains the existing pinned crash BASE. Use a fresh pass_dir per
attempt. `GATE_LITE_PLAY_ROOT` can retain a gate-owned launcher directory across
attempts, avoiding rebuilding all historical launchers at new absolute paths.
Keep that directory inside authorized storage. Actual builds and checks still run.

Use private Cargo storage and a portable Godot copy with explicit engine logs;
settings, temporary files, play data and evidence stay in pass-owned storage.
A copied `.godot` directory without resource `.import` sidecars is not a warm
import: the launcher sees the cache and runs only one import, which can fail on
theme fonts before their import completes. Prefer a genuine fresh double import
or a previously validated complete cache. Preserve failed attempts; do not
ignore font errors or splice a focused recheck into full-gate acceptance.

## Date

2026-12-18

## Source

- Owner brief: `/Users/rexxa/work/art-img-data/v5m2/BRIEF_M2MIN.md`, Step 0.
- FAST reference: `/Users/rexxa/work/v5m1-data/tools/mac-fast-gate.sh`.
- Existing checks: `tools/v8/gate.sh`, `tools/v8/smoke_fast.sh`, `tools/v8/test_play.sh`.
- Cold attempt: `/Users/rexxa/work/v5m2-data/gate-lite-step0-02/gate-lite/summary.tsv` (FAIL; main import).
- Godot isolation: https://docs.godotengine.org/en/stable/tutorials/io/data_paths.html#self-contained-mode

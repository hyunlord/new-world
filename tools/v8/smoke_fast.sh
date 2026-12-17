#!/usr/bin/env bash
# How to run: bash tools/v8/smoke_fast.sh [log_dir]        (heavy: cargo builds; run inside the mux2 lock)
#
# M1a fast smoke gate (budget: <= 90 s wall on the MacBook with both builds cached). Builds `phase_hash` from this
# commit twice, in persistent target dirs:
#   inc  = CARGO_INCREMENTAL=1, release incremental, no LTO            (rust/target/smoke-inc)
#   gate = CARGO_INCREMENTAL=0, no LTO, codegen-units 16 (fast gate)   (rust/target/smoke-gate)
# runs the colony scene for seeds 0..3 x 60 days headless in both (the existing daily physical-ledger and job
# invariants are checked inside), records the canonical per-phase state hash of every phase of every SMOKE_EVERY-th
# tick plus the final whole-state digest, and asserts every line identical across the two builds. On a mismatch it
# prints the first differing line and the tools/v8/first_divergence.sh command that localises it.
# Env: SMOKE_SEEDS (0..3), SMOKE_DAYS (60), SMOKE_EVERY (sampled tick period), SMOKE_JOBS (cargo -j, 10).
# D-V5M1-11: sample once per M1b day (1,200 ticks); use SMOKE_EVERY=60 for dense divergence diagnosis.
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd -P)"
LOG="${1:-$(mktemp -d)}"; mkdir -p "$LOG"; LOG="$(cd "$LOG" && pwd -P)"
SEEDS="${SMOKE_SEEDS:-0..3}" DAYS="${SMOKE_DAYS:-60}" EVERY="${SMOKE_EVERY:-1200}" JOBS="${SMOKE_JOBS:-10}"
T0=$(date +%s)
cd "$ROOT/rust" || exit 2
build() { # name env...
    local name=$1; shift
    env "$@" CARGO_TARGET_DIR="$ROOT/rust/target/smoke-$name" cargo build -j "$JOBS" --release -p sim-test \
        --bin phase_hash > "$LOG/build-$name.log" 2>&1
}
build inc CARGO_INCREMENTAL=1 CARGO_PROFILE_RELEASE_INCREMENTAL=true CARGO_PROFILE_RELEASE_LTO=false & PI=$!
build gate CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_INCREMENTAL=false CARGO_PROFILE_RELEASE_LTO=false \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 & PG=$!
wait $PI; RI=$?; wait $PG; RG=$?
T1=$(date +%s)
if [[ $RI -ne 0 || $RG -ne 0 ]]; then
    echo "SMOKE_FAST_FAIL build (inc exit $RI, gate exit $RG; logs in $LOG)"; exit 1
fi
run() { "$ROOT/rust/target/smoke-$1/release/phase_hash" --seeds "$SEEDS" --days "$DAYS" --every "$EVERY" \
        --out "$LOG/$1" > "$LOG/$1.out" 2>&1; }
run inc & PI=$!; run gate & PG=$!
wait $PI; RI=$?; wait $PG; RG=$?
T2=$(date +%s)
echo "smoke_fast: build $((T1 - T0)) s, runs $((T2 - T1)) s, total $((T2 - T0)) s (seeds $SEEDS x $DAYS days, every $EVERY ticks)"
cat "$LOG/gate.out"
if [[ $RI -ne 0 || $RG -ne 0 ]]; then
    echo "SMOKE_FAST_FAIL run (inc exit $RI, gate exit $RG): $(grep -h FAIL "$LOG/inc.out" "$LOG/gate.out" | head -3)"; exit 1
fi
FAIL=0
if ! cmp -s "$LOG/inc.out" "$LOG/gate.out"; then
    echo "SMOKE_FAST_FAIL final digests differ:"; diff "$LOG/inc.out" "$LOG/gate.out" | head -6; FAIL=1
fi
for f in "$LOG"/gate/seed*.txt; do
    n="$(basename "$f")"; s="${n#seed}"; s="${s%.txt}"
    if grep -q '^E ' "$f" "$LOG/inc/$n"; then echo "SMOKE_FAST_FAIL hash error: $(grep -h '^E ' "$f" | head -1)"; FAIL=1; fi
    if ! cmp -s "$f" "$LOG/inc/$n"; then
        first="$(diff "$LOG/inc/$n" "$f" | sed -n '2p')"
        echo "SMOKE_FAST_FAIL seed $s per-phase hash differs, first: $first"
        echo "  localise: bash tools/v8/first_divergence.sh rust/target/smoke-inc/release rust/target/smoke-gate/release $s $DAYS"
        FAIL=1
    fi
done
LINES=$(cat "$LOG"/gate/seed*.txt | grep -c '^T ')
[[ $FAIL -eq 0 ]] || exit 1
[[ $LINES -gt 0 ]] || { echo "SMOKE_FAST_FAIL no hash lines"; exit 1; }
echo "SMOKE_FAST_PASS identical per-phase hashes ($LINES sampled ticks) and final digests across inc and gate builds; $((T2 - T0)) s"

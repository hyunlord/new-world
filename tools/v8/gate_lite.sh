#!/usr/bin/env bash
# Usage: bash tools/v8/gate_lite.sh <pass_dir>
# MacBook landing gate. pass_dir contains gate-config.json and gatelock.json
# with the same fixture environment and unchanged crash configuration as M1b.
# Raw evidence stays outside the checkout; every build/Godot run holds mux2.
# GATE_LITE_PLAY_ROOT may reuse a gate-owned launcher cache across fresh attempts.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd -P)"
PD="${1:?usage: gate_lite.sh <pass_dir>}"
PD="$(cd "$PD" && pwd -P)"
TPL=/Users/rexxa/work/art-img-data/gate-template
export PYTHONDONTWRITEBYTECODE=1
cd "$ROOT"
[[ "$(uname -s)" == Darwin ]] || { echo 'gate_lite requires the MacBook'; exit 2; }
OUT="$PD/gate-lite"
SUMMARY="$OUT/summary.tsv"
if [[ "${GATE_LITE_CHILD:-0}" != 1 ]]; then
    mkdir "$OUT" # Never overwrite an earlier attempt.
    printf 'step\tseconds\tresult\texit_code\n' > "$SUMMARY"
    START=$(date +%s)
    RESULT=FAIL
    finish() {
        local code=$?
        printf 'TOTAL\t%s\t%s\t%s\n' "$(( $(date +%s) - START ))" "$RESULT" "$code" >> "$SUMMARY"
        cat "$SUMMARY"
    }
    trap finish EXIT
    trap 'exit 143' TERM
    trap 'exit 130' INT
    caffeinate -dims -w $$ &
    if [[ -n "${WORLDSIM_MUX2_LANE_FD:-}" ]]; then
        GATE_LITE_CHILD=1 bash "$0" "$PD"
    else
        GATE_LITE_CHILD=1 python3 "$TPL/hold-lock.py" --log "$PD/lock-times.tsv" --label gate_lite --quiet -- bash "$0" "$PD"
    fi
    RESULT=PASS
    exit 0
fi
python3 tools/v8/mux2_gate_lock.py --check
export GL_CONFIG="$PD/gate-config.json" GL_PASS_DIR="$PD"
export GL_CANDIDATE="$(git rev-parse HEAD)"
python3 - "$GL_CONFIG" "$PD/gatelock.json" "$ROOT" "$GL_CANDIDATE" <<'PY'
import json, pathlib, subprocess, sys
config, lock = (json.load(open(p)) for p in sys.argv[1:3])
assert pathlib.Path(config['candidate_worktree']).resolve() == pathlib.Path(sys.argv[3])
assert config['candidate_commit'] == sys.argv[4]
assert config['candidate_tree'] == subprocess.check_output(['git', 'rev-parse', 'HEAD^{tree}'], text=True).strip()
assert not subprocess.check_output(['git', 'status', '--porcelain', '--untracked-files=no'], text=True).strip(), 'tracked changes'
assert lock['crash']['seeds'] == '0..8' and lock['crash']['days'] == 48
PY
source "$TPL/gate-env.sh"
export PLAY_ROOT="${GATE_LITE_PLAY_ROOT:-$PLAY_ROOT}"
mkdir -p "$PLAY_ROOT"
export TMPDIR="$OUT/tmp" PLAY_DATA="$OUT/play-data" WORLDSIM_TEST_SETTINGS_DIR="$OUT/settings"
mkdir -p "$TMPDIR" "$PLAY_DATA" "$WORLDSIM_TEST_SETTINGS_DIR"
# A private portable editor and explicit logs keep editor state out of ~/Library.
# https://docs.godotengine.org/en/stable/tutorials/io/data_paths.html#self-contained-mode
mkdir -p "$OUT/godot/logs"
cp -cR "${GODOT_BIN%/Contents/MacOS/Godot}" "$OUT/godot/Godot.app"
touch "$OUT/godot/_sc_" "$OUT/godot/Godot.app/Contents/_sc_" "$OUT/godot/Godot.app/Contents/MacOS/_sc_"
export GATE_LITE_GODOT="$OUT/godot/Godot.app/Contents/MacOS/Godot" GATE_LITE_LOGS="$OUT/godot/logs"
cat > "$OUT/godot/run" <<'SH'
#!/bin/bash
exec "$GATE_LITE_GODOT" --log-file "$GATE_LITE_LOGS/$$.log" "$@"
SH
chmod +x "$OUT/godot/run"
export GODOT_BIN="$OUT/godot/run"
step() {
    local name="$1" start code=0
    shift
    # Check before each step that can compile, including nested play builds.
    python3 - "$ROOT" <<'PY'
import shutil, sys
assert shutil.disk_usage(sys.argv[1]).free >= 60 * 1024**3, 'disk guard: less than 60 GiB free'
PY
    start=$(date +%s)
    printf 'gate_lite: %s\n' "$name"
    if "$@" > "$OUT/$name.log" 2>&1; then
        case "$name" in
            crash) grep -q CRASH_PASS "$OUT/$name.log" || code=1 ;;
            play_check) [[ "$(grep -c '^PLAY_TEST_PASS' "$OUT/$name.log")" == 6 ]] || code=1 ;;
        esac
    else
        code=$?
    fi
    if [[ "$code" == 0 ]]; then
        printf '%s\t%s\tPASS\t0\n' "$name" "$(( $(date +%s) - start ))" >> "$SUMMARY"
    else
        printf '%s\t%s\tFAIL\t%s\n' "$name" "$(( $(date +%s) - start ))" "$code" >> "$SUMMARY"
        exit "$code"
    fi
}
# Exact FAST step 5 profile and existing skip list; no new fixture feature flags.
SKIPS=()
while IFS= read -r name; do
    [[ -z "$name" || "$name" == \#* ]] && continue
    SKIPS+=(--skip "$name")
done < "$TPL/slow-tests.txt"
cp "$TPL/slow-tests.txt" "$OUT/slow-tests.txt"
shasum -a 256 "$TPL/crash.sh" tools/v8/read_gate_checks.py > "$OUT/detector-sha256.txt"
step fmt bash -c 'cd rust && cargo fmt --all -- --check'
step clippy bash -c 'cd rust && cargo clippy --workspace --all-targets -- -D warnings'
step test_release bash -c 'cd rust && CARGO_TARGET_DIR=target/fasttest CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_INCREMENTAL=false cargo test --workspace --release --no-fail-fast -- --test-threads=8 "$@"' _ "${SKIPS[@]}"
step smoke_fast env SMOKE_EVERY=1200 bash tools/v8/smoke_fast.sh "$OUT/smoke"
step crash env W="$ROOT" GLC="$PD/gatelock.json" CRASH_BUILD=1 bash "$TPL/crash.sh" "$OUT"
step bridge_build bash -c 'cd rust && cargo build -p sim-bridge --profile game'
step godot_import bash -c 'bash tools/v8/run_bounded.sh 600 "$GODOT_BIN" --headless --path . --import --editor --quit && bash tools/v8/run_bounded.sh 600 "$GODOT_BIN" --headless --path . --import --editor --quit'
step gdscript_strict bash tools/v8/gdscript_strict_check.sh
step play_check bash tools/v8/test_play.sh

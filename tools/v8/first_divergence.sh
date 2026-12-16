#!/usr/bin/env bash
# How to run: tools/v8/first_divergence.sh <buildA> <buildB> <seed> <days>
#
# M1a: prints the first tick + system + entity/part + field at which two builds of the simulation differ.
# A build is either a cargo target profile directory holding `phase_hash` (e.g. rust/target/release), which runs the
# colony scene for <seed> x <days>, or any executable that builds its engine with sim_test::colony_engine (e.g. a test
# binary; extra arguments in FD_ARGS, e.g. FD_ARGS="spine_chain_log_house --exact --test-threads=1"), which is driven
# through WORLDSIM_PHASE_HASH_* (seed is then the test's own; <days> bounds the search).
# Pass 1 hashes every FD_EVERY ticks (default: one day); pass 2 hashes every phase of every tick between the last equal
# and the first differing sample; pass 3 dumps both states (RON) after the first differing phase and diffs them.
# Env: FD_OUT work dir (default a new mktemp dir), FD_TICKS_PER_DAY (default 1440), FD_EVERY, FD_ARGS.
# Exit 0 = identical, 1 = divergence found (report on stdout), 2 = usage/run error.
set -u
[[ $# -eq 4 ]] || { sed -n '2,13p' "$0"; exit 2; }
A="$1" B="$2" SEED="$3" DAYS="$4"
[[ "$A" != "$B" ]] || { echo "buildA and buildB are the same path: $A" >&2; exit 2; }
TPD="${FD_TICKS_PER_DAY:-1440}"; EVERY="${FD_EVERY:-$TPD}"; OUT="${FD_OUT:-$(mktemp -d)}"
END=$(( DAYS * TPD ))
mkdir -p "$OUT"
# run <build> <name> <from> <to> <every> [detail] [dump]: writes $OUT/<name>.txt
run() {
    local build="$1" name="$2" from="$3" to="$4" every="$5" detail="${6:-}" dump="${7:-}"
    local bin="$build"
    if [[ -d "$build" ]]; then
        bin="$build/phase_hash"; [[ -x "$bin" ]] || bin="$build/release/phase_hash"
        [[ -x "$bin" ]] || { echo "no phase_hash in $build" >&2; exit 2; }
        local args=(--seed "$SEED" --days "$DAYS" --out "$OUT/$name.d" --every "$every" --from "$from" --to "$to")
        [[ -n "$detail" ]] && args+=(--detail)
        [[ -n "$dump" ]] && args+=(--dump "$dump")
        "$bin" "${args[@]}" > "$OUT/$name.log" 2>&1
        rm -rf "$OUT/$name.txt.dump"; mv "$OUT/$name.d/seed$SEED.txt" "$OUT/$name.txt"
        [[ -d "$OUT/$name.d/seed$SEED.txt.dump" ]] && mv "$OUT/$name.d/seed$SEED.txt.dump" "$OUT/$name.txt.dump"
        rm -rf "$OUT/$name.d"
    else
        [[ -x "$bin" ]] || { echo "not executable: $bin" >&2; exit 2; }
        rm -rf "$OUT/$name.txt.dump"
        # shellcheck disable=SC2086
        WORLDSIM_PHASE_HASH_OUT="$OUT/$name.txt" WORLDSIM_PHASE_HASH_EVERY="$every" WORLDSIM_PHASE_HASH_FROM="$from" \
        WORLDSIM_PHASE_HASH_TO="$to" WORLDSIM_PHASE_HASH_DETAIL="${detail:+1}" WORLDSIM_PHASE_HASH_DUMP="$dump" \
            "$bin" ${FD_ARGS:-} > "$OUT/$name.log" 2>&1
    fi
    true
}
# first <fileA> <fileB> <prefix>: the first line (of that prefix) that differs, as "lineA|lineB"; empty if equal
first() {
    python3 - "$1" "$2" "$3" <<'PY'
import sys
pa = [l.rstrip('\n') for l in open(sys.argv[1]) if l.startswith(sys.argv[3])]
pb = [l.rstrip('\n') for l in open(sys.argv[2]) if l.startswith(sys.argv[3])]
for x, y in zip(pa, pb):
    if x != y:
        print(f"{x}|{y}"); break
else:
    if len(pa) != len(pb):
        print(f"{pa[len(pb)] if len(pa) > len(pb) else 'END'}|{pb[len(pa)] if len(pb) > len(pa) else 'END'}")
PY
}
echo "first_divergence: A=$A B=$B seed=$SEED days=$DAYS every=$EVERY out=$OUT"
run "$A" a1 0 "$END" "$EVERY"; run "$B" b1 0 "$END" "$EVERY"
grep -h '^E ' "$OUT/a1.txt" "$OUT/b1.txt" | head -3
D1="$(first "$OUT/a1.txt" "$OUT/b1.txt" 'T ')"
if [[ -z "$D1" ]]; then
    echo "IDENTICAL: $(grep -c '^T ' "$OUT/a1.txt") sampled ticks (every $EVERY) up to tick $END"; exit 0
fi
T1="$(echo "${D1%%|*}" | awk '{print $2}')"
[[ "$T1" =~ ^[0-9]+$ ]] || T1="$(echo "${D1##*|}" | awk '{print $2}')"
FROM=$(( T1 >= EVERY ? T1 - EVERY + 1 : 0 ))
echo "pass 1: first differing sampled tick $T1 (search $FROM..$T1)"
run "$A" a2 "$FROM" "$T1" 1 detail; run "$B" b2 "$FROM" "$T1" 1 detail
D2="$(first "$OUT/a2.txt" "$OUT/b2.txt" 'P ')"
[[ -n "$D2" ]] || { echo "pass 2 found no differing phase (state differs outside the hashed parts?)"; exit 1; }
read -r _ TICK INDEX SYSTEM _ <<< "${D2%%|*}"
echo "pass 2: FIRST DIVERGENCE tick=$TICK system_index=$INDEX system=$SYSTEM"
python3 - "${D2%%|*}" "${D2##*|}" <<'PY'
import sys
a = dict(kv.split('=') for kv in sys.argv[1].split()[5:])
b = dict(kv.split('=') for kv in sys.argv[2].split()[5:])
print("  differing parts:", " ".join(k for k in a if a.get(k) != b.get(k)) or "none")
PY
run "$A" a3 "$TICK" "$TICK" 1 "" "$TICK:$INDEX"; run "$B" b3 "$TICK" "$TICK" 1 "" "$TICK:$INDEX"
for f in "$OUT/a3.txt.dump"/*; do
    n="$(basename "$f")"
    cmp -s "$f" "$OUT/b3.txt.dump/$n" && continue
    echo "pass 3: $n differs (first lines; A then B):"
    diff "$f" "$OUT/b3.txt.dump/$n" | head -${FD_DIFF_LINES:-12} | cut -c1-600
done
exit 1

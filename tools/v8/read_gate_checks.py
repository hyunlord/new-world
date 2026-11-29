#!/usr/bin/env python3
"""M-READ gate verifiers: interleaved bench, core normalised comparison,
and the stall waiver. Called by gate.sh when READ_GATE_CONFIG is set.

Usage:
    python3 read_gate_checks.py bench <config_json> <log_dir>
    python3 read_gate_checks.py core_fixture <config_json> <log_dir>
    python3 read_gate_checks.py fixture_pair <name> <base_summary> <head_summary>
    python3 read_gate_checks.py stall_waiver <stall_log>
"""
import json
import math
import os
import re
import subprocess
import sys
import time
from pathlib import Path

from read_summary_normalise import first_difference, load_json, normalise_pair

ROOT = Path(__file__).resolve().parents[2]


def load_config(path):
    """Load and validate the READ gate config."""
    config = json.loads(Path(path).read_text())
    assert config.get("schema_version") == 1, "bad schema_version"
    for key in ("base_probe", "base_perf", "base_probe_sha256", "base_perf_sha256"):
        assert key in config and config[key], f"missing {key}"
    feature_first_mode(config)
    return config


def feature_first_mode(config) -> bool:
    """Select the explicit owner policy; absent mode preserves historical gates."""
    mode = config.get("evaluation_mode", "legacy")
    if type(mode) is not str or mode not in ("legacy", "feature_first"):
        raise ValueError("evaluation_mode must be legacy or feature_first")
    return mode == "feature_first"


def verify_binary(path, expected_sha256):
    """Check that a binary exists and matches its pinned sha256."""
    import hashlib
    p = Path(path)
    assert p.exists(), f"binary not found: {path}"
    actual = hashlib.sha256(p.read_bytes()).hexdigest()
    assert actual == expected_sha256, f"sha256 mismatch for {path}: {actual} != {expected_sha256}"


def wait_for_load(threshold=8, timeout=2700):
    """Wait until 1-min load average is below threshold."""
    start = time.time()
    while time.time() - start < timeout:
        loads = os.getloadavg()
        if len(loads) != 3 or any(type(value) not in (int, float) or not math.isfinite(value) or value < 0 for value in loads):
            raise ValueError("invalid load admission triplet")
        load1 = loads[0]
        if load1 < threshold:
            print(f"admission: quiet (1-min load {load1:.2f} < {threshold})")
            return loads
        time.sleep(30)
    raise RuntimeError(f"load did not drop below {threshold} in {timeout}s")


BENCH_SCENES = {"n200", "n1000", "n2000", "n200_script", "n200_side64", "n1000_wolves"}
BENCH_CEILINGS = {
    "n1000_mean_le_5ms", "n2000_mean_le_10ms", "bytes_per_agent_le_4096",
    "bytes_per_tile_le_96", "rss_per_agent_le_5120", "rss_per_tile_le_128",
}


def validate_bench_report(data, require_ceilings=True):
    """Require each producer scene once and literal PASS ceiling verdicts."""
    scenes = data.get("scenes")
    if not isinstance(scenes, list) or len(scenes) != len(BENCH_SCENES) or any(not isinstance(scene, dict) for scene in scenes) or {scene.get("label") for scene in scenes} != BENCH_SCENES:
        raise ValueError("bench: missing, duplicate, or unexpected scene coverage")
    for scene in scenes:
        for key in ("tick_mean_us", "tick_p99_us"):
            value = scene.get(key)
            if type(value) not in (int, float) or not math.isfinite(value) or value <= 0:
                raise ValueError(f"bench/{scene['label']}/{key}: invalid timing")
    if require_ceilings:
        ceilings = data.get("ceilings")
        if not isinstance(ceilings, dict) or ceilings.keys() != BENCH_CEILINGS:
            raise ValueError("bench: incomplete or unexpected ceiling coverage")
        for key, verdict in ceilings.items():
            if verdict != "PASS":
                raise ValueError(f"bench ceiling {key}: {verdict!r}, expected PASS")


# ── Interleaved bench ───────────────────────────────────────────────────

def bench(config_path, log_dir):
    """3-round interleaved bench, BASE vs HEAD, medians compared."""
    config = load_config(config_path)
    feature_first = feature_first_mode(config)
    justified = None
    if "bench_justified" in config:
        declaration = config["bench_justified"]
        if (not isinstance(declaration, dict)
                or set(declaration) != {"scene", "metric", "quote"}
                or any(not isinstance(value, str) for value in declaration.values())):
            raise ValueError("bench_justified requires exactly scene, metric, quote strings")
        scene, metric, quote = (declaration[key] for key in ("scene", "metric", "quote"))
        if scene not in BENCH_SCENES or metric not in ("tick_mean_us", "tick_p99_us"):
            raise ValueError("bench_justified has an unknown scene or metric")
        if not quote.strip() or quote not in (ROOT / "CHANGELOG.md").read_text():
            raise ValueError("bench_justified requires a nonempty exact CHANGELOG quote")
        justified = (scene, metric)
        print(f"bench justification: {scene}/{metric} cap=1.15 CHANGELOG quote={quote!r}")
    verify_binary(config["base_perf"], config["base_perf_sha256"])
    base_commit = config.get("base_commit")
    head_commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    if not isinstance(base_commit, str) or re.fullmatch(r"[0-9a-f]{40}", base_commit) is None:
        raise ValueError("bench: full base_commit required for arm provenance")
    if re.fullmatch(r"[0-9a-f]{40}", head_commit) is None:
        raise ValueError("bench: invalid candidate HEAD")
    commits = {"base": base_commit, "new": head_commit}
    head_perf = str(ROOT / "rust/target/release/worldsim_perf")
    assert Path(head_perf).exists(), f"HEAD perf not built: {head_perf}"
    out = Path(log_dir)
    out.mkdir(parents=True, exist_ok=True)

    base_bin = config["base_perf"]
    script = str(ROOT / "tools/v8/bench_script.json")
    # 3 rounds, interleaved
    for r in range(1, 4):
        for label, binary in [("base", base_bin), ("new", head_perf)]:
            load1, load5, load15 = wait_for_load()
            print(f"round {r} {label} load1={load1:.2f} load5={load5:.2f} load15={load15:.2f}")
            run_dir = out / f"{label}-r{r}"
            subprocess.check_call(
                [binary, "bench", "--out", str(run_dir), "--commands", script, "--repeats", "1", "--commit", commits[label]],
                cwd=str(ROOT),
                env={**os.environ, "WORLDSIM_GIT_SHA": commits[label]},
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )

    # Compute medians and compare
    scenes = {}
    for r in range(1, 4):
        for label in ("base", "new"):
            run_dir = out / f"{label}-r{r}" / "bench.json"
            data = load_json(run_dir)
            if data.get("commit") != commits[label]:
                raise ValueError(f"bench/{label}/r{r}: summary commit does not match the product arm")
            validate_bench_report(data, require_ceilings=label == "new")
            for scene in data["scenes"]:
                name = scene["label"]
                scenes.setdefault(name, {"base_mean": [], "new_mean": [], "base_p99": [], "new_p99": []})
                scenes[name][f"{label}_mean"].append(scene["tick_mean_us"])
                scenes[name][f"{label}_p99"].append(scene["tick_p99_us"])

    failures = []
    print(f"{'scene':<20} {'base':>10} {'new':>10} {'ratio':>8} {'verdict':>8}")
    print("-" * 60)
    for name in sorted(scenes):
        bm = sorted(scenes[name]["base_mean"])
        nm = sorted(scenes[name]["new_mean"])
        bp = sorted(scenes[name]["base_p99"])
        np_ = sorted(scenes[name]["new_p99"])
        b_med = bm[len(bm) // 2]
        n_med = nm[len(nm) // 2]
        ok_mean, ratio_mean = check_bench_ratio(
            b_med, n_med, 1.15 if justified == (name, "tick_mean_us") else 1.10)
        b_p99 = bp[len(bp) // 2]
        n_p99 = np_[len(np_) // 2]
        ok_p99, ratio_p99 = check_bench_ratio(
            b_p99, n_p99, 1.15 if justified == (name, "tick_p99_us") else 1.10)
        used_justification = False
        for metric, ratio, ok in (("tick_mean_us", ratio_mean, ok_mean),
                                  ("tick_p99_us", ratio_p99, ok_p99)):
            if justified == (name, metric) and ratio > 1.10 and ok:
                used_justification = True
                print(f"JUSTIFIED {name}/{metric} ratio={ratio:.9f} cap=1.15")
        verdict = "REPORT_ONLY" if feature_first else (("JUSTIFIED" if used_justification else "ok") if ok_mean and ok_p99 else "FAIL")
        print(f"{name:<20} {b_med:>10.1f} {n_med:>10.1f} {ratio_mean:>8.3f} {verdict:>8}")
        if not feature_first and not ok_mean:
            failures.append(f"{name} tick mean x{ratio_mean:.3f}")
        if not feature_first and not ok_p99:
            failures.append(f"{name} p99 x{ratio_p99:.3f}")


    if failures:
        print(f"READ_BENCH FAIL: {', '.join(failures)}")
        sys.exit(1)
    print("READ_BENCH PASS")


# D-S0-1 applies only to these existing ten-founder colony probe invocations.
# WorldGenConfig::colony fixes starting_agents=10; retained start.adults=10.
COLONY_FIXTURES = {
    "determinism": (10, 4), "soak": (20, 4), "story": (48, 2),
    "neighbours": (48, 2), "steward": (24, 2), "m6a_steward": (72, 2),
    "colony_u": (10, 4), "colony_soak": (20, 2), "knowledge": (4, 8),
    "soak_economy": (20, 4), "feature_smoke": (48, 8),
}


def colony_safety_rows(summary, name):
    """Read the actual probe fields; reject partial or unsupported fixture evidence."""
    days, count = COLONY_FIXTURES[name]
    try:
        if summary["scene"] != "colony" or type(summary["days"]) is not int or summary["days"] != days:
            raise ValueError(f"{name}: wrong scene or horizon")
        rows = summary["seeds"]
        if type(rows) is not list or len(rows) != count:
            raise ValueError(f"{name}: incomplete seed set")
        parsed = {}
        for row in rows:
            seed, alive = row["seed"], row["alive_end"]
            if type(seed) is not int or seed not in range(count) or seed in parsed:
                raise ValueError(f"{name}: invalid or duplicate seed")
            if type(row["days"]) is not int or row["days"] != days:
                raise ValueError(f"{name}/{seed}: wrong row horizon")
            if type(alive) is not int or alive < 0:
                raise ValueError(f"{name}/{seed}: invalid alive_end")
            adults = row["m4"]["start"]["adults"]
            if type(adults) is not int or adults != 10:
                raise ValueError(f"{name}/{seed}: unsupported founder start")
            losses = row["m4"]["lost"]
            if type(losses) is not list:
                raise ValueError(f"{name}/{seed}: missing loss history")
            for loss in losses:
                if (type(loss) is not list or len(loss) != 3
                        or type(loss[0]) is not int or not 0 <= loss[0] <= days * 1440
                        or type(loss[1]) is not str or not loss[1]
                        or type(loss[2]) is not int or loss[2] < 0):
                    raise ValueError(f"{name}/{seed}: invalid loss record")
            for key in ("ledger_violation_ticks", "reservation_violation_ticks"):
                if type(row[key]) is not int or row[key] != 0:
                    raise ValueError(f"{name}/{seed}: {key} must be zero")
            parsed[seed] = (alive, len(losses))
        return parsed
    except (KeyError, TypeError, IndexError) as error:
        raise ValueError(f"{name}: missing or malformed required probe field") from error


def compare_fixture(name, base, head, base_commit, changed, *, feature_first: bool = False):
    """Declared colony behavior changes get paired safety; all other worlds stay strict."""
    if name in COLONY_FIXTURES and name in changed:
        base_rows = colony_safety_rows(base, name)
        head_rows = colony_safety_rows(head, name)
        if feature_first:
            print(f"CHANGED FIXTURE {name}: technical invariants PASS; outcomes reported, safety in feature smoke")
            return
        for seed, (base_alive, base_lost) in base_rows.items():
            alive, lost = head_rows[seed]
            floor = max(0, base_alive - 2)
            if alive < floor:
                raise ValueError(f"{name}/{seed}: survivors {alive} below BASE-relative floor {floor}")
            if lost > base_lost:
                raise ValueError(f"{name}/{seed}: KnowledgeLost {lost} exceeds BASE {base_lost}")
        print(f"CHANGED FIXTURE {name}: BASE-relative safety PASS ({len(base_rows)} worlds)")
        return
    a_clean, b_clean, masked = normalise_pair(base, head, base_commit)
    difference = first_difference(a_clean, b_clean)
    if difference:
        raise ValueError(f"FIXTURE MISMATCH on {name}: {difference}")
    print(f"FIXTURE {name}: MATCH; excluded paths: {masked}")


def smoke_gate_rows(summary):
    """Q-K1 rows (seed, day, node, used_within_16d, card_lead_days) when every seed carries m4.lost_gate, else None."""
    rows = []
    for row in summary["seeds"]:
        gate = row.get("m4", {}).get("lost_gate")
        if gate is None:
            return None
        if type(gate) is not list:
            raise ValueError("smoke: m4.lost_gate is not a list")
        for entry in gate:
            if (type(entry) is not list or len(entry) != 4 or type(entry[0]) is not int or type(entry[1]) is not str
                    or type(entry[2]) is not bool or not (entry[3] is None or type(entry[3]) is int)):
                raise ValueError(f"smoke/{row.get('seed')}: malformed m4.lost_gate entry {entry!r}")
            rows.append((row["seed"], entry[0], entry[1], entry[2], entry[3]))
    return rows


def smoke_pair(base, head) -> None:
    """D-FEATURE-FIRST: paired collapse floor, not a per-world balance bar."""
    base_rows = colony_safety_rows(base, "feature_smoke")
    head_rows = colony_safety_rows(head, "feature_smoke")
    for seed, (base_alive, base_lost) in base_rows.items():
        alive, lost = head_rows[seed]
        print(f"smoke seed {seed}: alive BASE={base_alive} candidate={alive}; KnowledgeLost BASE={base_lost} candidate={lost}")
        if base_alive > 0 and alive == 0:
            raise ValueError(f"smoke/{seed}: candidate extinction where BASE survives")
    base_total = sum(lost for _, lost in base_rows.values())
    head_total = sum(lost for _, lost in head_rows.values())
    gate_rows = smoke_gate_rows(head)
    if gate_rows is not None:
        # Owner decision Q-K1 (ADR 0083): step 44 gates losses of knowledge used in this village within the 16 days
        # before the loss, and losses without a player-visible warning card >= 3 days before; never-used knowledge
        # lost after such a warning is reported, not gated.
        gated = [r for r in gate_rows if r[3] or r[4] is None or r[4] < 3]
        for seed, day, node, used, lead in gate_rows:
            kind = "GATED" if (used or lead is None or lead < 3) else "REPORTED"
            print(f"smoke loss {kind}: seed {seed} day {day} {node} used_within_16d={used} card_lead_days={lead}")
        if gated:
            raise ValueError(f"smoke KnowledgeLost gated (Q-K1: used within 16 d or warned < 3 d) {len(gated)} > 0")
        print(f"FEATURE_SMOKE PASS: 8 worlds x 48 days; KnowledgeLost BASE={base_total} candidate={head_total} "
              f"(Q-K1: gated 0, reported {len(gate_rows)})")
        return
    ceiling = 2 * base_total + 2
    if head_total > ceiling:
        raise ValueError(f"smoke KnowledgeLost {head_total} exceeds 2 * BASE {base_total} + 2 = {ceiling}")
    print(f"FEATURE_SMOKE PASS: 8 worlds x 48 days; KnowledgeLost BASE={base_total} candidate={head_total} ceiling={ceiling}")


def fixture_pair(name, base_path, head_path):
    """CLI adapter for the existing paired probe summaries."""
    config_path = os.environ.get("READ_GATE_CONFIG")
    config = load_config(config_path) if config_path else {}
    compare_fixture(name, load_json(base_path), load_json(head_path),
                    config.get("base_commit"), set(os.environ.get("READ_CHANGED_FIXTURES", "").split()),
                    feature_first=feature_first_mode(config))


# ── Core fixture normalised comparison ──────────────────────────────────

def core_fixture(config_path, log_dir):
    """Run baseline and colony worlds at BASE and HEAD, compare normalised."""
    config = load_config(config_path)
    verify_binary(config["base_probe"], config["base_probe_sha256"])
    head_probe = str(ROOT / "rust/target/release/worldsim_probe")
    assert Path(head_probe).exists(), f"HEAD probe not built: {head_probe}"
    out = Path(log_dir)
    out.mkdir(parents=True, exist_ok=True)
    base_probe = config["base_probe"]

    fixtures = [
        ("baseline", ["--scene", "game_v26", "--seeds", "0..4", "--days", "10", "--workers", "4"]),
        ("colony_u", ["--scene", "colony", "--seeds", "0..4", "--days", "10", "--workers", "4",
                       "--commands", "tools/v8/u_script.json", "--check-determinism"]),
        ("colony_soak", ["--scene", "colony", "--seeds", "0..2", "--days", "20", "--workers", "2",
                          "--commands", "tools/v8/soak_script.json"]),
    ]

    feature_first = feature_first_mode(config)
    if feature_first:
        fixtures.append(("feature_smoke", ["--scene", "colony", "--seeds", "0..8",
                          "--days", "48", "--workers", "4", "--steward", "on"]))

    for name, args in fixtures:
        for label, binary in [("base", base_probe), ("head", head_probe)]:
            run_dir = out / f"{label}_{name}"
            print(f"running {label} {name}: {binary} {args!r}")
            with (out / f"{label}_{name}.log").open("w") as log:
                subprocess.check_call(
                    [binary] + args + ["--out", str(run_dir)],
                    cwd=str(ROOT), stdout=log, stderr=subprocess.STDOUT,
                )

    # Compare each fixture using the registered pairwise schema policy.
    for name, _ in fixtures:
        base_summary = load_json(out / f"base_{name}/summary.json")
        head_summary = load_json(out / f"head_{name}/summary.json")
        if name == "feature_smoke":
            smoke_pair(base_summary, head_summary)
        else:
            compare_fixture(name, base_summary, head_summary, config.get("base_commit"),
                            set(os.environ.get("READ_CHANGED_FIXTURES", "").split()),
                            feature_first=feature_first)

    # Check colony determinism
    determ_log = out / "head_colony_u.log"
    if determ_log.exists() and "DETERMINISM PASS" not in determ_log.read_text():
        print("CORE_FIXTURE FAIL: colony determinism")
        sys.exit(1)

    print("READ_CORE_FIXTURE PASS")


# ── Stall waiver ────────────────────────────────────────────────────────

def stall_waiver(stall_report_path):
    """Verify the M-UX2.1/M6a stall waiver on a stall-report.json.
    - Capture complete
    - At each zoom, ≤2 post-warmup frames > 50 ms and none > 60 ms
    """
    path = Path(stall_report_path)
    assert path.exists(), f"stall report not found: {stall_report_path}"
    report = load_json(path)
    if report.get("complete") is not True:
        raise SystemExit("stall capture not complete")
    arms = report.get("arms")
    if not isinstance(arms, list) or len(arms) != 2 or any(not isinstance(arm, dict) or type(arm.get("zoom")) not in (int, float) for arm in arms) or {arm["zoom"] for arm in arms} != {1.0, 0.5}:
        raise SystemExit("stall requires exactly zoom 1.0 and 0.5 arms")

    waiver_used = False
    for arm in arms:
        zoom = arm.get("zoom", "?")
        if arm.get("capture_complete") is not True:
            raise SystemExit(f"zoom {zoom}: capture not complete")
        # Post-warmup frames: those after the arm's score.warmup_seconds, as the strict verify counts them (M3D-SWITCH:
        # the 2D buildings render_warmup flag is gone with the 2D layers).
        warmup_s = arm.get("score", {}).get("warmup_seconds")
        if type(warmup_s) not in (int, float):
            raise SystemExit(f"zoom {zoom}: missing score.warmup_seconds")
        pw_frames = [s.get("interval_ms") for s in arm.get("samples", []) if s.get("elapsed_seconds", 0) > warmup_s]
        if not pw_frames or any(type(frame) not in (int, float) or not math.isfinite(frame) or frame <= 0 for frame in pw_frames):
            raise SystemExit(f"zoom {zoom}: missing or invalid post-warmup frames")
        over_50 = [round(f, 3) for f in pw_frames if f > 50.0]
        over_60 = [round(f, 3) for f in pw_frames if f > 60.0]
        if over_60:
            print(f"STALL FAIL: zoom {zoom} has {len(over_60)} post-warmup frames > 60 ms: {over_60}")
            sys.exit(1)
        if len(over_50) > 2:
            print(f"STALL FAIL: zoom {zoom} has {len(over_50)} post-warmup frames > 50 ms (max 2): {over_50}")
            sys.exit(1)
        if over_50:
            waiver_used = True
            print(f"MUX2_STALL_WAIVER_USED zoom={zoom} frames_over_50ms={over_50}")
        else:
            print(f"STALL zoom={zoom}: {len(pw_frames)} post-warmup frames, max {max(pw_frames):.1f} ms")

    if not waiver_used:
        print("STALL PASS (no waiver needed)")
    else:
        print("STALL PASS (waiver used)")


# ── Bench ratio rule (for unit tests) ──────────────────────────────────

def check_bench_ratio(base_median, new_median, limit=1.10):
    """Return (pass, ratio)."""
    if any(type(value) not in (int, float) or not math.isfinite(value) or value <= 0 for value in (base_median, new_median, limit)):
        raise ValueError("bench ratio requires finite positive numbers")
    ratio = new_median / base_median
    return ratio <= limit, ratio


def check_stall_frames(frames, max_over_50=2, max_ms=60.0):
    """Return (pass, over_50_count, max_frame)."""
    if not frames or any(type(frame) not in (int, float) or not math.isfinite(frame) or frame <= 0 for frame in frames):
        return False, 0, 0
    over_50 = [f for f in frames if f > 50.0]
    over_60 = [f for f in frames if f > max_ms]
    ok = len(over_50) <= max_over_50 and len(over_60) == 0
    return ok, len(over_50), max(frames) if frames else 0


if __name__ == "__main__":
    if len(sys.argv) < 2:
        print(__doc__)
        sys.exit(2)
    cmd = sys.argv[1]
    if cmd == "mode":
        print("feature_first" if feature_first_mode(load_config(sys.argv[2])) else "legacy")
    elif cmd == "bench":
        bench(sys.argv[2], sys.argv[3])
    elif cmd == "core_fixture":
        core_fixture(sys.argv[2], sys.argv[3])
    elif cmd == "fixture_pair":
        fixture_pair(sys.argv[2], sys.argv[3], sys.argv[4])
    elif cmd == "stall_waiver":
        stall_waiver(sys.argv[2])
    else:
        print(f"unknown command: {cmd}", file=sys.stderr)
        sys.exit(2)

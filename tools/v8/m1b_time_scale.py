#!/usr/bin/env python3
"""M1b time contract: rescale tick-valued fields in the colony RON data from a 1,440-tick day to a 1,200-tick day.

One tick was one minute; after M1b a day is 1,200 ticks (10 Hz, 120 s at 1x), so every duration or time-of-day value
measured in ticks scales by 1200/1440 = 5/6 (rounded half up, a non-zero value stays >= 1). Minute-valued fields
(*_minute, *_minutes: clock times, slacks) stay minutes (SimResources::minute_of_day reads them). Per-day and
per-hour rates are not ticks and are left alone; per-tick rates live in Rust and are converted there.

usage: m1b_time_scale.py table DATA_DIR      print field, file, line, old, new (no write)
       m1b_time_scale.py apply DATA_DIR      rewrite the files in place (run once; refuses a second run)
"""
import re
import sys
from pathlib import Path

OLD_DAY, NEW_DAY = 1440, 1200
FIELD = re.compile(r'\b([a-z_]*_ticks)(\s*:\s*)(\d+)\b')
MARK = '// m1b_time_scale: 1200-tick day\n'


def scale(v: int) -> int:
    if v == 0:
        return 0
    return max(1, (v * NEW_DAY * 2 + OLD_DAY) // (OLD_DAY * 2))


# Files parsed into WorldRules (story, wildlife, mood, neighbours): WorldRules::on_day rescales them at world build.
RULE_FED = {'story.ron', 'wildlife.ron', 'mood.ron', 'neighbours.ron'}


def main() -> int:
    if len(sys.argv) != 3 or sys.argv[1] not in ('table', 'apply'):
        print(__doc__)
        return 2
    mode, root = sys.argv[1], Path(sys.argv[2])
    rows = []
    for p in sorted(root.glob('*.ron')):
        if p.name in RULE_FED:
            continue
        text = p.read_text()
        if MARK in text:
            if mode == 'apply':
                print(f'{p.name}: already scaled', file=sys.stderr)
                return 1
            continue
        out = []
        for n, line in enumerate(text.splitlines(keepends=True), 1):
            def sub(m: re.Match) -> str:
                old = int(m.group(3))
                new = scale(old)
                rows.append((m.group(1), p.name, n, old, new))
                return f'{m.group(1)}{m.group(2)}{new}'
            out.append(line if line.lstrip().startswith('//') else FIELD.sub(sub, line))
        if mode == 'apply' and any(r[1] == p.name for r in rows):
            p.write_text(MARK + ''.join(out))
    for r in rows:
        print('\t'.join(map(str, r)))
    changed = sum(1 for r in rows if r[3] != r[4])
    print(f'# {len(rows)} fields, {changed} changed', file=sys.stderr)
    return 0


if __name__ == '__main__':
    assert scale(1440) == 1200 and scale(60) == 50 and scale(1) == 1 and scale(0) == 0 and scale(45) == 38
    sys.exit(main())

#!/usr/bin/env python3
"""How well a run kept to its frame cap, from its telemetry file.

The telemetry file (LARP_TELEMETRY_JSONL, one per run with the launchers)
counts every title frame from the first: frames_total, on_pace_total (within
2 ms of the frame clock's interval) and missed_total (half an interval late
or more, so a tick was lost). This script takes the counts at the end of the
warm-up and at the end of the run and reports the share in between.

Usage:
    python scripts/lock-report.py logs\\telemetry-20261210-210000.jsonl
    python scripts/lock-report.py "logs\\telemetry-*.jsonl"      (newest file)
    python scripts/lock-report.py run.jsonl --warmup 300 --target 99.99

Exit status 0 when the on-pace share meets --target, 1 when it does not,
2 when the file has no pacing counts (a larp.exe older than these fields).
"""

from __future__ import annotations

import argparse
import glob
import json
import os
import sys


def newest(pattern: str) -> str:
    found = glob.glob(pattern)
    if not found:
        sys.exit(f"no file matches {pattern}")
    return max(found, key=os.path.getmtime)


def records(path: str):
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            try:
                yield json.loads(line)
            except json.JSONDecodeError:
                continue  # a line cut short when the run ended


def counts(r: dict) -> tuple[int, int, int] | None:
    try:
        return int(r["frames_total"]), int(r["on_pace_total"]), int(r["missed_total"])
    except (KeyError, TypeError, ValueError):
        return None


def report(path: str, warmup_s: float) -> dict | None:
    start = end = None
    pace_ms = capped = None
    worst_minute = None
    longest = 0.0
    for r in records(path):
        c = counts(r)
        if c is None:
            continue
        uptime = r.get("uptime_ms", 0) / 1000.0
        if uptime < warmup_s:
            start = c
            continue
        end = c
        pace_ms = r.get("pace_ms", pace_ms)
        capped = r.get("pace_capped", capped)
        pct = r.get("on_pace_pct")
        if isinstance(pct, (int, float)):
            worst_minute = pct if worst_minute is None else min(worst_minute, pct)
        if isinstance(r.get("longest_ms"), (int, float)):
            longest = max(longest, r["longest_ms"])
    if end is None:
        return None
    start = start or (0, 0, 0)
    frames = end[0] - start[0]
    on_pace = end[1] - start[1]
    missed = end[2] - start[2]
    return {
        "frames": frames,
        "on_pace": on_pace,
        "missed": missed,
        "on_pace_pct": 100.0 * on_pace / frames if frames else 0.0,
        "missed_pct": 100.0 * missed / frames if frames else 0.0,
        "pace_ms": pace_ms,
        "capped": capped,
        "worst_minute_pct": worst_minute,
        "longest_ms": longest,
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("file", help="telemetry .jsonl, or a pattern (the newest match is read)")
    ap.add_argument("--warmup", type=float, default=120.0,
                    help="seconds from start left out (loading, shader compiling); default 120")
    ap.add_argument("--target", type=float, default=99.99, help="on-pace share to pass, percent; default 99.99")
    args = ap.parse_args()
    path = newest(args.file) if any(ch in args.file for ch in "*?[") else args.file
    r = report(path, args.warmup)
    if r is None:
        print(f"{path}: no pacing counts after {args.warmup:.0f} s "
              "(run longer, or use a larp.exe built with the lock telemetry)")
        return 2
    rate = 1000.0 / r["pace_ms"] if r["pace_ms"] else 0.0
    print(f"file:          {path}")
    print(f"frame clock:   {r['pace_ms']:.3f} ms ({rate:.2f} fps), "
          f"{'capped' if r['capped'] else 'NOT capped: set LARP_FRAME_RATE=30'}")
    print(f"frames:        {r['frames']} after the first {args.warmup:.0f} s")
    print(f"on pace:       {r['on_pace_pct']:.3f}% (within 2 ms of the interval)")
    print(f"missed a tick: {r['missed']} frames ({r['missed_pct']:.3f}%)")
    if r["worst_minute_pct"] is not None:
        print(f"worst minute:  {r['worst_minute_pct']:.2f}% on pace")
    print(f"longest frame: {r['longest_ms']:.1f} ms")
    ok = r["on_pace_pct"] >= args.target
    print(f"target {args.target}%: {'met' if ok else 'not met'}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())

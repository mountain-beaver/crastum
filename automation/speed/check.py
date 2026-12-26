#!/usr/bin/env python3
"""automation/speed.sh [ci|local|all] [--update] [--bin FILE] [--baseline FILE] [--no-build] [--rounds N]

Exit: 0 fine, 1 worse than the baseline, 75 the machine is too busy to time, 2 broken (which
includes a baseline that does not cover the run: take a new one with --update)."""
import argparse
import fnmatch
import json
import sys
import time
from pathlib import Path

import collect

# (metric pattern, relative tolerance, absolute tolerance), the first match wins. Set from the
# measured noise: sizes, request sizes and store counts repeat exactly, page layouts by 1-2.
TOLERANCE = [
    ("size.desktop_binary.bytes", 0.02, 0), ("size.*", 0.02, 1024), ("request.*", 0.01, 0),
    ("store.*.ms", 0.40, 0.3), ("store.*.sql_statements", 0.0, 1), ("store.*.sql_steps", 0.05, 50),
    ("store.*.allocs", 0.05, 50), ("store.*.alloc_bytes", 0.05, 20000),
    ("web.*.nodes", 0.03, 5), ("web.*.title", 0.0, 1), ("web.*.storage", 0.0, 2), ("web.*.requests", 0.0, 1),
    ("web.*.style_recalcs", 0.15, 5), ("web.*", 0.10, 3),
    ("*.title_writes", 0.0, 1), ("*.commands_per_step", 0.10, 0.1), ("*.commands", 0.0, 2), ("*.nodes", 0.03, 5),
    ("*.fps", 0.10, 0), ("transition.frames500", 0.15, 1),
    ("start.*_ms", 0.20, 40), ("lesson.open_ms", 0.20, 40), ("transition.*_ms", 0.35, 20),
    ("press.*_ms", 0.35, 6), ("*.frame_p95_ms", 0.15, 3),
]
HIGHER_IS_BETTER = ("*.fps", "*.frames500")
BASELINE = collect.HERE / "baseline.json"


def entry(name, value, profile):
    rel, absolute = next((r, a) for pattern, r, a in TOLERANCE if fnmatch.fnmatch(name, pattern))
    better = "higher" if any(fnmatch.fnmatch(name, p) for p in HIGHER_IS_BETTER) else "lower"
    unit = name.rsplit(".", 1)[-1].rsplit("_", 1)[-1]
    unit = unit if unit in ("bytes", "chars", "ms", "fps") else "count"
    return {"value": value, "tolerance": rel, "tolerance_abs": absolute, "unit": unit, "profile": profile, "better": better}


def limit(e):
    sign = 1 if e["better"] == "lower" else -1
    return e["value"] * (1 + sign * e["tolerance"]) + sign * e["tolerance_abs"]


def verdict(e, now):
    sign = 1 if e["better"] == "lower" else -1
    if sign * (now - limit(e)) > 1e-9:
        return "WORSE"
    gain = sign * (e["value"] - now)
    return "better" if gain > abs(e["value"]) * e["tolerance"] + e["tolerance_abs"] else "ok"


def compare(base, values, profiles):
    """The rows of the table, and the baseline metrics of a measured profile that are missing."""
    missing = [n for n, e in base.items() if e["profile"] in profiles and n not in values]
    rows = [(name, profile, base.get(name), now, verdict(base[name], now) if name in base else "new")
            for name, (now, profile) in sorted(values.items())]
    return rows, missing


def exit_code(rows, missing, busy):
    if any(r[4] == "WORSE" for r in rows):
        return 1
    if busy:
        return 75
    return 2 if missing or any(r[4] == "new" for r in rows) else 0


def updated(base, values, profiles):
    """The new baseline: measured profiles are replaced, a tolerance edited by hand stays."""
    new = {n: e for n, e in base.items() if e["profile"] not in profiles}
    for name, (value, profile) in values.items():
        new[name] = entry(name, value, profile)
        if name in base:
            new[name] |= {k: base[name][k] for k in ("tolerance", "tolerance_abs")}
    return dict(sorted(new.items()))


def number(x):
    return "-" if x is None else f"{x:,.3f}".rstrip("0").rstrip(".")


def table(rows):
    print(f"{'metric':42} {'profile':7} {'baseline':>12} {'now':>12} {'change':>8} {'limit':>12}  verdict")
    for name, profile, e, now, v in rows:
        was = e["value"] if e else None
        change = f"{(now - was) / was * 100:+.1f}%" if was else "-"
        print(f"{name:42} {profile:7} {number(was):>12} {number(now):>12} {change:>8} {number(e and limit(e)):>12}  {v}")


def measure(a):
    """Returns ({name: (value, profile)}, {name: [min, max]}, why the timings were refused)."""
    if not a.no_build:
        collect.build()
    values, spread, busy = {}, {}, None
    if a.profile in ("ci", "all"):
        values |= {k: (v, "ci") for k, v in collect.ci().items()}
    if a.profile in ("local", "all"):
        binary = a.bin.resolve() if a.bin else collect.desktop_binary()
        try:
            got, spread = collect.local(binary, a.rounds)
            values |= {k: (v, "local") for k, v in got.items()}
        except collect.Busy as e:
            busy = str(e)
    return values, spread, busy


def arguments():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("profile", nargs="?", default="ci", choices=("ci", "local", "all"))
    p.add_argument("--update", action="store_true", help="write what was measured into the baseline")
    p.add_argument("--bin", type=Path, help="desktop program for the local profile, default: build it")
    p.add_argument("--baseline", type=Path, default=BASELINE)
    p.add_argument("--no-build", action="store_true", help="measure the last build")
    p.add_argument("--rounds", type=int, default=3)
    return p.parse_args()


def main():
    a, started = arguments(), time.time()
    base = json.loads(a.baseline.read_text())["metrics"] if a.baseline.is_file() else {}
    values, spread, busy = measure(a)
    (collect.WORK / "last.json").write_text(json.dumps({"values": values, "spread": spread, "busy": busy}, indent=1))
    profiles = {profile for _, profile in values.values()}
    rows, missing = compare(base, values, profiles)
    table(rows)
    worse = [r[0] for r in rows if r[4] == "WORSE"]
    print(f"\n{len(values)} metrics, {len(worse)} worse, {time.time() - started:.0f} s, load {collect.load():.1f}")
    for name in worse:
        print(f"WORSE: {name}")
    if busy:
        print(f"local profile not measured: {busy}")
    if a.update:
        a.baseline.write_text(json.dumps({"metrics": updated(base, values, profiles)}, indent=1) + "\n")
        print(f"baseline written: {a.baseline} ({len(values)} metrics)")
        return 75 if busy else 0
    code = exit_code(rows, missing, busy)
    if code == 2:
        print(f"the baseline does not cover this run (missing: {missing[:5]}); take a new one with --update")
    return code


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception as e:  # anything unexpected is "broken", never "worse"
        print(f"speed check broken: {e}", file=sys.stderr)
        sys.exit(2)

#!/usr/bin/env python3
"""Stage 06 quality checks that are not browser tests. Run inside the dev shell.

    quality_06.py boundaries        crate, tree and UI package boundaries (with a self-test)
    quality_06.py licenses <out>    licences of every Rust crate and npm package against the allowed set
    quality_06.py e2e <out.txt> <steps.tsv> <logs-dir>   writes out/e2e.txt from the step logs of this run
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def run(*cmd: str, cwd: Path = ROOT) -> str:
    return subprocess.run(cmd, cwd=cwd, check=True, capture_output=True, text=True).stdout


# ------------------------------------------------------------------ boundaries

# Which workspace crate may depend on which (docs/core.md, docs/ui-architecture.md): the core
# knows nothing of the others; the store and the tutor build on the core; the WASM bindings
# take the core and the pure tutor; the desktop host takes all three and nothing takes it.
ALLOWED_EDGES = {
    "atlas-core": set(),
    "atlas-store": {"atlas-core"},
    "atlas-tutor": {"atlas-core"},
    "atlas-web": {"atlas-core", "atlas-tutor"},
    "atlas-desktop": {"atlas-core", "atlas-store", "atlas-tutor"},
}

# Crates a tree must never contain: (package, target, forbidden crate names, why).
FORBIDDEN_IN_TREE = [
    ("atlas-core", None, {"tauri", "rusqlite", "tokio", "reqwest", "wasm-bindgen", "web-sys", "js-sys", "keyring"}, "the core is pure"),
    ("atlas-store", None, {"tauri", "tokio", "reqwest", "wasm-bindgen", "keyring"}, "the store is storage only"),
    ("atlas-web", "wasm32-unknown-unknown", {"tauri", "rusqlite", "tokio", "reqwest", "keyring", "rustls", "libsqlite3-sys"}, "the WASM bundle has no host, database or network"),
]

# UI packages: file prefix -> modules it may not import (regex on the import path).
UI_RULES = [
    ("ui/src/lib/bridge/desktop.ts", r"wasm/pkg", "the desktop bridge never loads the WASM core"),
    ("ui/src/lib/bridge/web.ts", r"@tauri-apps", "the web bridge never touches the Tauri API"),
    ("ui/src/lib/bridge/", r"(\.\./)+(screens|shell)/", "the bridge does not depend on screens or the shell"),
    ("ui/src/lib/ui/", r"(\.\./)+(screens|shell)/", "the component kit does not depend on screens or the shell"),
    ("ui/src/lib/ui/", r"(\.\./)+bridge/(native|webstore|desktop|web)\b", "the component kit does not call an adapter"),
    ("ui/src/lib/design/", r"(\.\./)+(screens|shell|bridge)/", "design tokens depend on nothing in the app"),
]
# Files that may import a module at all.
UI_ONLY_IN = [
    (r"from '@tauri-apps/", {"ui/src/lib/bridge/index.ts", "ui/src/lib/bridge/desktop.ts", "ui/src/lib/bridge/native.ts", "ui/src/lib/bridge/tutor-native.ts"}, "only the desktop bridge imports the Tauri API"),
    (r"wasm/pkg/atlas_web", {"ui/src/lib/bridge/web.ts"}, "only the web bridge loads the WASM bindings"),
    (r"\binvoke\(", {"ui/src/lib/bridge/native.ts", "ui/src/lib/bridge/tutor-native.ts", "ui/src/lib/bridge/desktop.ts"}, "only the native adapters call the host"),
]


def edge_violations(graph: dict[str, set[str]]) -> list[str]:
    bad = []
    for crate, deps in graph.items():
        allowed = ALLOWED_EDGES.get(crate)
        if allowed is None:
            bad.append(f"{crate}: not in the boundary table (add it to ALLOWED_EDGES)")
            continue
        for d in sorted(deps - allowed):
            bad.append(f"{crate} depends on {d}; allowed: {sorted(allowed) or 'nothing in the workspace'}")
    return bad


def workspace_graph() -> dict[str, set[str]]:
    meta = json.loads(run("cargo", "metadata", "--format-version", "1", "--locked", "--no-deps"))
    names = {p["name"] for p in meta["packages"]}
    return {p["name"]: {d["name"] for d in p["dependencies"] if d["name"] in names} for p in meta["packages"]}


def tree_crates(pkg: str, target: str | None, features: list[str]) -> set[str]:
    cmd = ["cargo", "tree", "--locked", "-p", pkg, "-e", "normal,build", "--prefix", "none", "--format", "{p}"]
    if target:
        cmd += ["--target", target]
    cmd += features
    return {ln.split()[0] for ln in run(*cmd).splitlines() if ln.strip()}


def ui_files() -> list[Path]:
    out = []
    for ext in ("*.ts", "*.svelte"):
        out += [p for p in (ROOT / "ui/src").rglob(ext) if "node_modules" not in p.parts and "/wasm/pkg/" not in p.as_posix()]
    return out


# `import ... from 'x'` and `export ... from 'x'` (also over several lines: the names in braces may
# be listed one per line), a bare `import 'x'` and `import('x')`. A quote or a semicolon ends the
# statement head, so a string in between cannot swallow the next statement.
IMPORT_RX = re.compile(
    r"^[ \t]*(?:import|export)\b[^;'\"]*?\bfrom\s*['\"][^'\"]+['\"]"
    r"|^[ \t]*import\s*['\"][^'\"]+['\"]"
    r"|\bimport\s*\([^)]*\)",
    re.M,
)


def ui_violations(files: dict[str, str]) -> list[str]:
    bad = []
    for path, text in files.items():
        if path.endswith(".test.ts") or "/lint/" in path or path.endswith(".fixture.ts"):
            continue
        imports = "\n".join(IMPORT_RX.findall(text))
        for prefix, rx, why in UI_RULES:
            if path.startswith(prefix) and re.search(rx, imports):
                bad.append(f"{path}: {why}")
        for rx, allowed, why in UI_ONLY_IN:
            if re.search(rx, text) and path not in allowed:
                bad.append(f"{path}: {why}")
    return bad


def cmd_boundaries():
    problems: list[str] = []
    # Self-test first: the checks must catch planted violations, or a clean result means nothing.
    planted = {"atlas-core": {"atlas-store"}, "atlas-store": {"atlas-core", "atlas-tutor"}, "atlas-web": {"atlas-desktop"}}
    got = edge_violations(planted)
    assert len(got) == 3, got
    assert edge_violations({k: set(v) for k, v in ALLOWED_EDGES.items()}) == []
    fake = {
        "ui/src/screens/x/Y.svelte": "import { invoke } from '@tauri-apps/api/core'\ninvoke('x')",
        "ui/src/lib/ui/K.svelte": "import a from '../../screens/lesson/S.svelte'",
        "ui/src/lib/bridge/desktop.ts": "import m from '../wasm/pkg/atlas_web'",
        "ui/src/lib/bridge/web.ts": "import { x } from '@tauri-apps/api/core'",
        # The same violations over several lines: a one-line pattern would miss them.
        "ui/src/screens/m/Multi.svelte": "<script>\nimport {\n  invoke,\n  convertFileSrc,\n} from '@tauri-apps/api/core'\n</script>",
        "ui/src/lib/ui/Multi.svelte": "import {\n  a,\n  b,\n} from '../../screens/lesson/S.svelte'",
    }
    got = ui_violations(fake)
    assert len(got) >= 7, got
    assert any("Multi.svelte" in g for g in got if g.startswith("ui/src/screens/m")), got
    assert any(g.startswith("ui/src/lib/ui/Multi.svelte") for g in got), got
    print("boundaries self-test: planted violations are all caught")

    graph = workspace_graph()
    problems += edge_violations(graph)
    for name in sorted(graph):
        print(f"crate {name} -> {sorted(graph[name]) or '(no workspace crate)'}")
    for pkg, target, forbidden, why in FORBIDDEN_IN_TREE:
        feats = ["--no-default-features"] if pkg == "atlas-web" else []
        present = tree_crates(pkg, target, feats)
        hit = sorted(present & forbidden)
        print(f"tree {pkg} ({target or 'host'}): {len(present)} crates, forbidden present: {hit or 'none'}")
        if hit:
            problems.append(f"{pkg} pulls in {hit}: {why}")
    # The pure tutor builds for the browser without its adapters (network, processes).
    pure = tree_crates("atlas-tutor", "wasm32-unknown-unknown", ["--no-default-features"])
    hit = sorted(pure & {"tokio", "reqwest", "rustls", "tempfile", "tauri", "rusqlite"})
    print(f"tree atlas-tutor (wasm32, no adapters): {len(pure)} crates, forbidden present: {hit or 'none'}")
    if hit:
        problems.append(f"atlas-tutor without adapters pulls in {hit}")

    files = {p.relative_to(ROOT).as_posix(): p.read_text(encoding="utf-8") for p in ui_files()}
    problems += ui_violations(files)
    print(f"ui: {len(files)} source files checked against {len(UI_RULES)} import rules and {len(UI_ONLY_IN)} only-in rules")
    if problems:
        print("BOUNDARY VIOLATIONS:")
        for p in problems:
            print("  " + p)
        sys.exit(1)
    print("boundaries: clean")


# ------------------------------------------------------------------ licences

ALLOWED_LICENSES = {
    "MIT", "MIT-0", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "ISC", "BSD-2-Clause", "BSD-3-Clause",
    "Unicode-3.0", "Unicode-DFS-2016", "Zlib", "Unlicense", "0BSD", "CC0-1.0", "BSL-1.0", "CDLA-Permissive-2.0",
    # File-level copyleft, compatible with distributing under MIT OR Apache-2.0; the five crates
    # (cssparser, cssparser-macros, dtoa-short, option-ext, selectors) are listed in docs/dependencies.md.
    "MPL-2.0",
}
# A scan that sees almost nothing is not a pass: the dependency tree has 533 crates and the UI one
# runtime package today; these floors only go up.
MIN_RUST_CRATES = 400
MIN_NPM_PACKAGES = 1
# Packages with no licence field in their manifest (a licence file instead): none allowed silently.
NO_FIELD_ALLOWED: dict[str, str] = {}


def spdx_ok(expr: str) -> bool:
    """True when the expression can be satisfied with allowed licences only (OR: any, AND: all)."""
    s = expr.replace("/", " OR ").replace("(", " ( ").replace(")", " ) ")
    tokens = s.split()
    pos = 0

    def parse_or() -> bool:
        nonlocal pos
        v = parse_and()
        while pos < len(tokens) and tokens[pos] == "OR":
            pos += 1
            r = parse_and()
            v = v or r
        return v

    def parse_and() -> bool:
        nonlocal pos
        v = parse_atom()
        while pos < len(tokens) and tokens[pos] == "AND":
            pos += 1
            r = parse_atom()
            v = v and r
        return v

    def parse_atom() -> bool:
        nonlocal pos
        if tokens[pos] == "(":
            pos += 1
            v = parse_or()
            pos += 1  # ")"
            return v
        name = tokens[pos]
        pos += 1
        if pos + 1 < len(tokens) and tokens[pos] == "WITH":
            name = f"{name} WITH {tokens[pos + 1]}"
            pos += 2
        return name in ALLOWED_LICENSES

    return parse_or()


def cmd_licenses(out: str):
    # Self-test of the evaluator.
    assert spdx_ok("MIT OR Apache-2.0") and spdx_ok("MIT/Apache-2.0") and spdx_ok("Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT")
    assert spdx_ok("(MIT OR Apache-2.0) AND Unicode-3.0") and spdx_ok("MIT OR Apache-2.0 OR LGPL-2.1-or-later")
    assert not spdx_ok("GPL-3.0-only") and not spdx_ok("MIT AND GPL-2.0-only") and not spdx_ok("AGPL-3.0-or-later OR LGPL-2.1-only")
    meta = json.loads(run("cargo", "metadata", "--format-version", "1", "--locked"))
    rows, bad, counts = [], [], {}
    for p in meta["packages"]:
        lic = p.get("license")
        if not lic:
            if p["name"] in NO_FIELD_ALLOWED:
                lic = NO_FIELD_ALLOWED[p["name"]]
            else:
                bad.append(f"{p['name']} {p['version']}: no licence field")
                continue
        ok = spdx_ok(lic)
        counts[lic] = counts.get(lic, 0) + 1
        rows.append((p["name"], p["version"], lic, ok))
        if not ok:
            bad.append(f"{p['name']} {p['version']}: {lic}")
    npm = json.loads(run("pnpm", "--dir", "ui", "licenses", "list", "--json", "--prod"))
    npm_rows = []
    for lic, pkgs in npm.items():
        for pk in pkgs:
            ok = spdx_ok(lic)
            npm_rows.append((pk["name"], ",".join(pk["versions"]), lic, ok))
            if not ok:
                bad.append(f"npm {pk['name']}: {lic}")
    if len(rows) < MIN_RUST_CRATES or len(npm_rows) < MIN_NPM_PACKAGES:
        sys.exit(f"the licence scan saw {len(rows)} Rust crates and {len(npm_rows)} npm packages: at least {MIN_RUST_CRATES} and {MIN_NPM_PACKAGES} are expected")
    outp = Path(out)
    outp.parent.mkdir(parents=True, exist_ok=True)
    lines = [f"allowed: {sorted(ALLOWED_LICENSES)}", f"rust crates in Cargo.lock: {len(rows)}", f"npm runtime packages: {len(npm_rows)}", ""]
    for lic, n in sorted(counts.items(), key=lambda x: -x[1]):
        lines.append(f"{n:5d}  {lic}")
    lines += ["", "npm (runtime):"] + [f"  {n} {v}  {lic}" for n, v, lic, _ in npm_rows]
    lines += ["", "violations:"] + (["  " + b for b in bad] or ["  none"])
    outp.write_text("\n".join(lines) + "\n")
    print("\n".join(lines[:4]))
    print(f"licence classes: {len(counts)}; violations: {len(bad)}")
    if bad:
        print("\n".join(bad))
        sys.exit(1)
    # The copyleft crates the docs promise.
    deps = (ROOT / "docs/dependencies.md").read_text()
    for name in ("cssparser", "selectors", "option-ext", "dtoa-short"):
        if name not in deps:
            sys.exit(f"docs/dependencies.md does not mention the MPL-2.0 crate {name}")
    print("licences: every crate and npm runtime package is under the allowed set")


# ------------------------------------------------------------------ e2e.txt

SUITES = [
    # (step name, what it covers, doubles / emulation)
    ("e2e", "D2 browser suite: every route at 7 viewports, axe, keyboard, themes, motion, layout shift", "web build; real WASM core; browser store; no native"),
    ("e2e-core", "stage 02 behavioural suite: right and wrong answers in every topic, exam with resume, plan apply and undo, notes", "web build; real WASM core"),
    ("e2e-tutor", "stage 05ui suite: consent, streamed reply, Teach me X, models, PDF import", "desktop bundle on the fixture host (the real host commands with the Tauri mock runtime; the provider is a local fixture model server, not a real model)"),
    ("e2e-learning", "stage 04ui suite: review, evidence, map, calibration, plan graph, mixed check, lab, delayed transfer", "web build; real WASM core; time moved with Playwright's clock"),
    ("e2e-quality", "stage 06 suite: behavioural matrix at 7 viewports, full accessibility pass, port faults U5 to U7", "web build and the test build with the fault hook; zoom is the layout of 200 %, the screen reader is the accessibility tree"),
]


def step_log(steps: Path, logs: Path, name: str) -> tuple[str, str] | None:
    for ln in steps.read_text().splitlines()[1:]:
        f = ln.split("\t")
        if f[0] == name:
            return f[1], (ROOT / f[3]).read_text(errors="replace") if (ROOT / f[3]).exists() else ""
    return None


def cmd_e2e(out: str, steps: str, logs: str):
    stp, lg = Path(steps), Path(logs)
    perf = json.loads((ROOT / "out/06/perf/env.json").read_text())
    lines = [
        "# End-to-end results, stage 06",
        "",
        f"Source: git {perf['git_head'][:12]} (source hash {perf['source_hash_sha256'][:16]}); each count is read from the log of the gate step named in the first column.",
        f"Engines: Playwright chromium {perf['playwright_browsers']['chromium']}, firefox {perf['playwright_browsers']['firefox']}, webkit {perf['playwright_browsers']['webkit']} (Playwright's WebKit build, not WebKitGTK). Native WebKitGTK {perf['webkitgtk']} is exercised separately by the native smokes below.",
        "Viewports of the plan (7): 320x640, 360x800, 393x873, 640x360, 768x1024, 1280x720, 1440x900. The D2 suite covers every route at all seven; the stage 06 matrix covers answers, attachments, notes, navigation and the lab at all seven in all three engines.",
        "",
        "## Browser suites (web build)",
        "",
        "| Step | Result | Passed | What it covers | Test doubles and emulation |",
        "|---|---|---|---|---|",
    ]
    total = 0
    for name, what, doubles in SUITES:
        r = step_log(stp, lg, name)
        if r is None:
            lines.append(f"| {name} | not run | | {what} | {doubles} |")
            continue
        rc, text = r
        m = re.findall(r"(\d+) passed", text)
        n = int(m[-1]) if m else 0
        total += n
        lines.append(f"| {name} | {'PASS' if rc == '0' else 'FAIL'} | {n} | {what} | {doubles} |")
    lines += ["", f"Browser tests passed in this run: {total}.", "", "## Native WebKitGTK (separate, real host binary under Xvfb)", "", "| Step | Result | What it proves |", "|---|---|---|"]
    native = [
        ("native-launch", "a real window shows the value from the Tauri command, exits 0"),
        ("native-lesson-dark", "lesson screenshot, dark"),
        ("native-lab-light", "lab screenshot, light"),
        ("native-store", "an answer typed with real keys and a note survive a restart"),
        ("native-tutor-smoke", "a hint through a loopback fixture model (consent approved with a real key)"),
        ("native-review-smoke", "a review answered with evidence is found after a restart"),
        ("native-perf-launch", "release binary: five cold and five warm launches (measured; goal verdict in performance.md)"),
        ("native-perf-pss", "release binary: idle PSS of the process tree (measured; goal verdict in performance.md)"),
        ("native-perf-latency", "slider input to the next frame in the real WebView of the debug host, which has the probe (measured; goal verdict in performance.md)"),
    ]
    for name, what in native:
        r = step_log(stp, lg, name)
        lines.append(f"| {name} | {('PASS' if r[0] == '0' else 'FAIL') if r else 'not run'} | {what} |")
    lines += [
        "",
        "## What is real and what is not",
        "",
        "- Real: the Rust core (as WASM in the web build, native in the host), the store (browser storage or SQLite), real keys and pointer events in Chromium, Firefox and WebKit, the native window of WebKitGTK driven with xdotool.",
        "- Test doubles: the tutor provider is a local fixture server (no external model, no key, no cost); the desktop bundle in the browser suite talks to the fixture host (Tauri mock runtime), not to a window; the clock of the delayed-transfer tests is Playwright's.",
        "- Emulation: touch is Playwright's touch emulation (no finger on glass); 200 % zoom is a 640x360 viewport at devicePixelRatio 2, not the browser zoom control; the screen reader is the browser's accessibility tree, not NVDA, Orca or VoiceOver; Playwright's WebKit is not WebKitGTK; the display is Xvfb with software rendering.",
        "- Not covered: a physical device (DEVICE-CHECK.md), a real Wayland session with a GPU, Windows and macOS, a real screen reader, a real model provider (live checks are never part of the gate).",
    ]
    Path(out).write_text("\n".join(lines) + "\n")
    print(f"wrote {out}: {total} browser tests")


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "boundaries":
        cmd_boundaries()
    elif cmd == "licenses":
        cmd_licenses(sys.argv[2])
    elif cmd == "e2e":
        cmd_e2e(sys.argv[2], sys.argv[3], sys.argv[4])
    else:
        sys.exit(__doc__)

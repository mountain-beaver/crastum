"""Builds the tree this file is in and collects its metrics."""
import gzip
import json
import os
import shutil
import statistics
import subprocess
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
WORK = Path(os.environ.get("SPEED_WORK") or ROOT / "target" / "speed").resolve()
CARGO_TARGET = Path(os.environ.get("CARGO_TARGET_DIR") or WORK / "cargo").resolve()
LOAD_LIMIT = 6.0
BENCH = WORK / "speedbench"


class Busy(Exception):
    """A timing may not be taken now."""


def run(cmd, cwd=ROOT, env=None, timeout=1800):
    p = subprocess.run([str(c) for c in cmd], cwd=cwd, capture_output=True, text=True, timeout=timeout,
                       env={**os.environ, **(env or {})})
    if p.returncode:
        raise RuntimeError(f"{Path(str(cmd[0])).name} failed ({p.returncode}): {(p.stderr or p.stdout)[-2000:]}")
    return p.stdout


def boxed(cmd):
    """Hides the graphics card from a browser or a window where bubblewrap can (the owner's machine)."""
    box = ["bwrap", "--dev-bind", "/", "/", "--dev", "/dev", "--tmpfs", "/dev/shm", "--setenv", "LIBGL_ALWAYS_SOFTWARE", "1", "--"]
    if shutil.which("bwrap") and subprocess.run([*box, "true"], capture_output=True).returncode == 0:
        return [*box, *cmd]
    return list(cmd)


def build_bench():
    crate = HERE / "bench"
    shutil.copy(ROOT / "Cargo.lock", crate / "Cargo.lock")  # the versions the app is built with
    run(["cargo", "build", "--release", "--quiet", "--manifest-path", crate / "Cargo.toml", "--target-dir", CARGO_TARGET])
    shutil.copy(CARGO_TARGET / "release" / "speedbench", BENCH)


def build():
    """The wasm core, both bundles (outside the tree) and the bench."""
    WORK.mkdir(parents=True, exist_ok=True)
    run(["bash", ROOT / "automation" / "build-wasm.sh"])
    vite = ["node", "node_modules/vite/bin/vite.js", "build", "--logLevel", "error"]
    run([*vite, "--outDir", WORK / "dist"], cwd=ROOT / "ui")
    run([*vite, "--mode", "app", "--outDir", WORK / "dist-app"], cwd=ROOT / "ui")
    build_bench()


def sizes():
    app, web = WORK / "dist-app", WORK / "dist"

    def total(pattern):
        return sum(f.stat().st_size for f in app.rglob(pattern) if f.is_file())

    def largest(root, pattern):
        return max(root.glob(pattern), key=lambda f: f.stat().st_size)

    def packed(f):
        return len(gzip.compress(f.read_bytes(), 9, mtime=0))

    wasm = largest(web / "assets", "*.wasm")
    return {
        "size.app_total.bytes": total("*"),
        "size.app_js.bytes": total("*.js"),
        "size.app_css.bytes": total("*.css"),
        "size.app_entry_js.bytes": largest(app / "assets", "index-*.js").stat().st_size,
        "size.web_entry_js_gzip.bytes": packed(largest(web / "assets", "index-*.js")),
        "size.wasm.bytes": wasm.stat().st_size,
        "size.wasm_gzip.bytes": packed(wasm),
    }


def bench(*args):
    return json.loads(run([BENCH, *args]))


def seed():
    """The synthetic year, made anew by the code under test."""
    shutil.rmtree(WORK / "year", ignore_errors=True)
    bench("seed", WORK / "year")


def year_copy():
    shutil.rmtree(WORK / "db", ignore_errors=True)
    shutil.copytree(WORK / "year", WORK / "db")
    return WORK / "db"


def ci():
    """Numbers that do not depend on how busy the machine is."""
    seed()
    out = sizes()
    out |= bench("request")
    out |= bench("counts", year_copy())
    web = run(boxed(["python3", HERE / "web_counts.py", WORK / "dist"]))
    return out | json.loads(web.strip().splitlines()[-1])


def load():
    return os.getloadavg()[0]


def wait_calm():
    end = time.time() + float(os.environ.get("SPEED_WAIT", "60"))
    while load() >= LOAD_LIMIT:
        if time.time() > end:
            raise Busy(f"load {load():.1f} is above {LOAD_LIMIT:g}")
        time.sleep(3)


def desktop_binary():
    """The desktop program as this tree builds it."""
    run(["pnpm", "--dir", "ui", "run", "build:app"])
    run(["cargo", "build", "--release", "--locked", "-p", "atlas-desktop", "--target-dir", CARGO_TARGET])
    return CARGO_TARGET / "release" / "atlas-desktop"


def local(binary, rounds):
    """Alternating rounds (window, store, window, store ...): the median and the spread of each."""
    seed()
    shim = WORK / "shim.so"
    run(["cc", "-shared", "-fPIC", "-O2", HERE / "shim.c", "-o", shim, "-ldl"])
    seen = {}
    for i in range(rounds):
        wait_calm()
        got = json.loads(run(boxed(["python3", HERE / "window.py", binary, shim, WORK / "window"]), timeout=180))
        wait_calm()
        got |= bench("times", year_copy())
        got["size.desktop_binary.bytes"] = binary.stat().st_size
        print(f"  round {i + 1}/{rounds} done, load {load():.1f}", flush=True)
        for k, v in got.items():
            seen.setdefault(k, []).append(v)
    values = {k: statistics.median(v) for k, v in seen.items()}
    return values, {k: [min(v), max(v)] for k, v in seen.items()}

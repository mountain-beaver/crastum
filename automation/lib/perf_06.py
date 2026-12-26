#!/usr/bin/env python3
"""Stage 06 measurements (reference/TESTING.md, "Measurements"). Run inside the dev shell.

    perf_06.py env      <out-dir>                       equipment, versions, build flags, source hash
    perf_06.py sizes    <out-dir> --dist D --release B   artifact sizes in MiB (web, WASM, binary, package)
    perf_06.py launch   <out-dir> --binary B             5 cold and 5 warm launches to the first usable lesson
    perf_06.py pss      <out-dir> --binary B             idle PSS of the whole process tree after 60 s
    perf_06.py latency-native <out-dir> --binary DEBUG   input-to-next-frame in the real WebView (debug host)
    perf_06.py web      <out-dir> --dist D               latency, idle redraws, slider-before-title in 3 engines
    perf_06.py report   <out-dir> --md out/performance.md   PASS or FAIL against the targets

Every subcommand writes <out-dir>/<name>.json with the raw numbers; `report` reads them all.
Nothing here needs root: the page cache is evicted with posix_fadvise(DONTNEED) where possible,
never by dropping system caches.
"""

from __future__ import annotations

import argparse
import gzip
import io
import json
import math
import os
import platform
import re
import shutil
import signal
import statistics
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
MIB = 1024 * 1024

# Initial engineering goals of reference/TESTING.md ("ThinkPad T15 class machine").
TARGETS = {
    "download_mib": 25.0,
    "core_wasm_gzip_mib": 1.5,
    "launch_median_s": 1.0,
    "idle_pss_mib": 150.0,
    "latency_p95_ms": 50.0,
}

# Owner decision of 2026-12-18 (D-72): the absolute idle PSS goal is missed on this stack because
# of the system WebKitGTK floor; that is not a gate failure when Atlas's own share over an empty
# WebView of the same host (measured in the same run after the same idle time) is within this
# limit, the baseline was really measured, and the profile and the experiments are published.
ATLAS_ADDON_LIMIT_MIB = 64.0
IDLE_SECONDS_MIN = 60.0
MIN_LATENCY_SAMPLES = 100
LAUNCH_RUNS = 5
# `comm` of the WebKit helper processes is cut at 15 characters by the kernel.
WEBKIT_PROCESSES = ("WebKitWebProces", "WebKitNetworkPr")


def sh(*cmd, **kw) -> str:
    return subprocess.run(cmd, check=True, capture_output=True, text=True, **kw).stdout.strip()


def sh_try(*cmd) -> str:
    try:
        return subprocess.run(cmd, capture_output=True, text=True, timeout=30).stdout.strip()
    except Exception as e:  # noqa: BLE001
        return f"unavailable ({e})"


def dump(out: Path, name: str, data: dict):
    out.mkdir(parents=True, exist_ok=True)
    (out / f"{name}.json").write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")
    print(f"perf: wrote {out / (name + '.json')}")


def load(out: Path, name: str) -> dict | None:
    p = out / f"{name}.json"
    return json.loads(p.read_text()) if p.is_file() else None


def p95(xs: list[float]) -> float:
    s = sorted(xs)
    return s[min(len(s) - 1, math.ceil(0.95 * len(s)) - 1)]


def pctl(xs: list[float], q: float) -> float:
    s = sorted(xs)
    return s[min(len(s) - 1, max(0, math.ceil(q * len(s)) - 1))]


# ----------------------------------------------------------------------------- environment


def cmd_env(args):
    out = Path(args.out)
    cpu = sh_try("lscpu")
    model = re.search(r"Model name:\s*(.+)", cpu)
    os_pretty = re.search(r'PRETTY_NAME="?([^"\n]+)', Path("/etc/os-release").read_text())
    power = {}
    for d in sorted(Path("/sys/class/power_supply").glob("*")):
        t = (d / "type").read_text().strip() if (d / "type").exists() else "?"
        if t in ("Mains", "Battery"):
            key = "online" if t == "Mains" else "status"
            f = d / key
            power[d.name] = f"{t}: {key}={f.read_text().strip()}" if f.exists() else t
    gov = Path("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
    mem = re.search(r"MemTotal:\s+(\d+) kB", Path("/proc/meminfo").read_text())
    head = sh("git", "rev-parse", "HEAD", cwd=ROOT)
    dirty = sh("git", "status", "--porcelain", "--untracked-files=no", cwd=ROOT)
    # Hash of the sources: every tracked file the build reads, as the git tree of HEAD plus the
    # working-tree diff of tracked files (so a dirty tree gets another hash).
    diff = subprocess.run(["git", "diff", "HEAD"], cwd=ROOT, capture_output=True).stdout
    import hashlib

    src = hashlib.sha256(head.encode() + diff).hexdigest()
    webkit = sh_try("pkg-config", "--modversion", "webkit2gtk-4.1")
    py = None
    try:
        from playwright.sync_api import sync_playwright

        with sync_playwright() as pw:
            py = {n: getattr(pw, n).launch().version for n in ("chromium", "firefox", "webkit")}
            for n in py:
                pass
    except Exception as e:  # noqa: BLE001
        py = {"error": str(e)}
    manifest = (ROOT / "Cargo.toml").read_text()
    prof_lines = []
    on = False
    for ln in manifest.splitlines():
        if ln.strip() == "[profile.release]":
            on = True
            continue
        if on and (ln.startswith("[") or not ln.strip()):
            break
        if on:
            prof_lines.append(ln.strip())
    prof = "; ".join(prof_lines)
    data = {
        "os": os_pretty.group(1) if os_pretty else platform.platform(),
        "kernel": platform.release(),
        "cpu": model.group(1).strip() if model else platform.processor(),
        "cpu_threads": os.cpu_count(),
        "ram_mib": int(mem.group(1)) // 1024 if mem else None,
        "power": power or {"note": "no battery or mains device in /sys/class/power_supply (desktop or VM)"},
        "cpu_governor": gov.read_text().strip() if gov.exists() else "not exposed",
        "display": "Xvfb 1280x800x24 (software rendering: LIBGL_ALWAYS_SOFTWARE=1, WEBKIT_DISABLE_DMABUF_RENDERER=1); no GPU, no real compositor",
        "webkitgtk": webkit,
        "playwright_browsers": py,
        "rustc": sh_try("rustc", "-V"),
        "cargo": sh_try("cargo", "-V"),
        "node": sh_try("node", "-v"),
        "build_flags": {
            "release_profile": prof or "see Cargo.toml",
            "release_command": "cargo build --release -p atlas-desktop --locked (UI: vite build --mode desktop)",
            "web_wasm": "cargo build -p atlas-web --target wasm32-unknown-unknown --locked --release, then wasm-bindgen --target web",
            "RUSTFLAGS": os.environ.get("RUSTFLAGS", "(unset)"),
        },
        "git_head": head,
        "tree_dirty_tracked_files": bool(dirty),
        "source_hash_sha256": src,
        "measured_at": time.strftime("%Y-%m-%d %H:%M:%S %z"),
    }
    dump(out, "env", data)


# ----------------------------------------------------------------------------- sizes


def gz_size(data: bytes) -> int:
    return len(gzip.compress(data, 9))


def dir_sizes(d: Path) -> dict:
    raw = gz = 0
    files = 0
    for p in sorted(d.rglob("*")):
        if p.is_file():
            b = p.read_bytes()
            raw += len(b)
            gz += gz_size(b)
            files += 1
    return {"files": files, "raw_mib": raw / MIB, "gzip_per_file_mib": gz / MIB}


def deb_installed_bytes(deb: Path) -> int:
    """Sum of the file sizes inside data.tar.* of a .deb (an ar archive), without dpkg."""
    raw = deb.read_bytes()
    pos = 8
    while pos < len(raw):
        name = raw[pos : pos + 16].decode().strip()
        size = int(raw[pos + 48 : pos + 58].decode().strip())
        body = raw[pos + 60 : pos + 60 + size]
        pos += 60 + size + (size & 1)
        if name.startswith("data.tar"):
            mode = "r:*"
            with tarfile.open(fileobj=io.BytesIO(body), mode=mode) as tf:
                return sum(m.size for m in tf.getmembers() if m.isfile())
    return 0


def cmd_sizes(args):
    out = Path(args.out)
    dist = ROOT / args.dist
    res: dict = {"web_dist": dir_sizes(dist)}
    wasm = sorted(dist.glob("assets/*.wasm"))
    assert wasm, "no WASM in the web bundle"
    b = wasm[0].read_bytes()
    res["core_wasm"] = {"file": wasm[0].name, "raw_mib": len(b) / MIB, "gzip_mib": gz_size(b) / MIB}
    # The web demo as a download: the whole bundle as one tar.gz.
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz", compresslevel=9) as tf:
        tf.add(dist, arcname="web-demo")
    res["web_demo_tar_gz_mib"] = len(buf.getvalue()) / MIB
    rel = ROOT / args.release
    rb = rel.read_bytes()
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz", compresslevel=9) as tf:
        tf.add(rel, arcname="atlas-desktop")
    res["release_binary"] = {
        "path": args.release,
        "raw_mib": len(rb) / MIB,
        "tar_gz_mib": len(buf.getvalue()) / MIB,
        "note": "the UI and the WASM-free desktop bundle are embedded in the binary; the WebKitGTK runtime comes from the system and is not counted",
    }
    deb = sorted((ROOT / "target/release/bundle/deb").glob("*.deb"))
    if deb:
        res["deb_package"] = {
            "file": deb[0].name,
            "compressed_mib": deb[0].stat().st_size / MIB,
            "installed_mib": deb_installed_bytes(deb[0]) / MIB,
        }
    else:
        res["deb_package"] = None
    appimage = sorted((ROOT / "target/release/bundle/appimage").glob("*.AppImage"))
    res["appimage"] = (
        {"file": appimage[0].name, "mib": appimage[0].stat().st_size / MIB} if appimage else None
    )
    res["model_weights_mib"] = 0.0
    res["notes"] = {
        "system_runtime": "WebKitGTK, GTK and glibc are system packages (Nix closure here); listed separately, not in the download",
        "optional_model_weights": "none ship with Atlas (local models are the learner's own Ollama install)",
    }
    # The download figure judged against the 25 MiB goal: the largest installer we can build here.
    res["download_mib"] = max(
        res["web_demo_tar_gz_mib"],
        res["release_binary"]["tar_gz_mib"],
        (res["deb_package"] or {}).get("compressed_mib", 0.0),
    )
    dump(out, "sizes", res)


# ----------------------------------------------------------------------------- native session


class Display:
    """A private Xvfb with a cookie and a private session bus, as automation/lib/native_smoke.sh."""

    def __init__(self, work: Path):
        self.work = work
        work.mkdir(parents=True, exist_ok=True)
        self.auth = work / "Xauthority"
        self.auth.touch(mode=0o600)
        cookie = os.urandom(16).hex()
        subprocess.run(
            ["xauth", "-f", str(self.auth), "nmerge", "-"],
            input=f"ffff 0000  0000  0012 4d49542d4d414749432d434f4f4b49452d31 0010 {cookie}\n",
            text=True,
            check=True,
        )
        r, w = os.pipe()
        self.xvfb = subprocess.Popen(
            ["Xvfb", "-displayfd", str(w), "-auth", str(self.auth), "-screen", "0", "1280x800x24", "-br", "-nolisten", "tcp"],
            pass_fds=(w,),
            stderr=open(work / "xvfb.log", "wb"),
        )
        os.close(w)
        num = b""
        t = time.time()
        while b"\n" not in num and time.time() - t < 15:
            num += os.read(r, 16)
        os.close(r)
        self.name = ":" + num.decode().strip()
        conf = work / "session-bus.conf"
        conf.write_text(
            '<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"\n'
            ' "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">\n'
            "<busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen><auth>EXTERNAL</auth>"
            '<policy context="default"><allow send_destination="*" eavesdrop="true"/>'
            '<allow eavesdrop="true"/><allow own="*"/></policy></busconfig>\n'
        )
        self.bus_conf = conf

    def env(self, profile: Path, extra: dict | None = None) -> dict:
        e = {k: v for k, v in os.environ.items() if k not in ("WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "LD_LIBRARY_PATH")}
        for d in ("config", "data", "cache", "runtime"):
            (profile / d).mkdir(parents=True, exist_ok=True)
        (profile / "runtime").chmod(0o700)
        e.update(
            DISPLAY=self.name,
            XAUTHORITY=str(self.auth),
            GDK_BACKEND="x11",
            XDG_CONFIG_HOME=str(profile / "config"),
            XDG_DATA_HOME=str(profile / "data"),
            XDG_CACHE_HOME=str(profile / "cache"),
            XDG_RUNTIME_DIR=str(profile / "runtime"),
            NO_AT_BRIDGE="1",
            WEBKIT_DISABLE_DMABUF_RENDERER="1",
            LIBGL_ALWAYS_SOFTWARE="1",
        )
        e.update(extra or {})
        return e

    def close(self):
        self.xvfb.terminate()
        try:
            self.xvfb.wait(10)
        except subprocess.TimeoutExpired:
            self.xvfb.kill()


class App:
    """One launch of the binary: stderr is read with timestamps from the moment of exec."""

    def __init__(self, disp: Display, binary: Path, profile: Path, extra_env: dict | None = None):
        self.lines: list[tuple[float, str]] = []
        env = disp.env(profile, extra_env)
        self.t0 = time.monotonic()
        self.proc = subprocess.Popen(
            ["dbus-run-session", f"--config-file={disp.bus_conf}", "--", str(binary)],
            env=env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
            start_new_session=True,
        )
        self._th = threading.Thread(target=self._read, daemon=True)
        self._th.start()

    def _read(self):
        for raw in self.proc.stderr:
            self.lines.append((time.monotonic() - self.t0, raw.decode(errors="replace").rstrip()))

    def wait_line(self, pattern: str, timeout: float) -> tuple[float, str] | None:
        rx = re.compile(pattern)
        end = time.monotonic() + timeout
        seen = 0
        while time.monotonic() < end:
            # A snapshot: the reader thread appends meanwhile, and `seen` counts exactly the
            # lines that were looked at (reading len(self.lines) afterwards could skip some).
            snapshot = self.lines[seen:]
            seen += len(snapshot)
            for t, ln in snapshot:
                if rx.search(ln):
                    return t, ln
            if self.proc.poll() is not None:
                time.sleep(0.05)
                for t, ln in self.lines[seen:]:
                    if rx.search(ln):
                        return t, ln
                return None
            time.sleep(0.005)
        return None

    def tree(self) -> list[int]:
        """The binary's pid and all its descendants (WebKit's web and network processes)."""
        kids: dict[int, list[int]] = {}
        names: dict[int, str] = {}
        for d in Path("/proc").iterdir():
            if not d.name.isdigit():
                continue
            try:
                st = (d / "stat").read_text()
                rp = st.rindex(")")
                fields = st[rp + 2 :].split()
                ppid = int(fields[1])
                kids.setdefault(ppid, []).append(int(d.name))
                names[int(d.name)] = st[st.index("(") + 1 : rp]
            except (OSError, ValueError):
                continue
        # The session wrapper is the pid we started; its child that is not dbus-daemon is the app.
        root = [p for p in kids.get(self.proc.pid, []) if names.get(p, "") != "dbus-daemon"]
        out, stack = [], list(root)
        while stack:
            p = stack.pop()
            out.append(p)
            stack.extend(kids.get(p, []))
        return sorted(out)

    def stop(self):
        try:
            os.killpg(self.proc.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        try:
            self.proc.wait(10)
        except subprocess.TimeoutExpired:
            os.killpg(self.proc.pid, signal.SIGKILL)
            self.proc.wait(5)


def evict(paths: set[Path]) -> int:
    """Drops clean page-cache pages of the files (no root needed). Returns the number evicted."""
    n = 0
    for p in paths:
        try:
            fd = os.open(p, os.O_RDONLY)
        except OSError:
            continue
        try:
            os.posix_fadvise(fd, 0, 0, os.POSIX_FADV_DONTNEED)
            n += 1
        except OSError:
            pass
        finally:
            os.close(fd)
    return n


def mapped_files(pids: list[int]) -> set[Path]:
    out: set[Path] = set()
    for pid in pids:
        try:
            for ln in (Path(f"/proc/{pid}/maps")).read_text().splitlines():
                parts = ln.split(None, 5)
                if len(parts) == 6 and parts[5].startswith("/"):
                    out.add(Path(parts[5]))
        except OSError:
            continue
    return out


def lib_files(binary: Path) -> set[Path]:
    """Shared libraries of the binary and of the WebKit helper processes (from ldd and /usr/lib trees)."""
    out = {binary}
    for ln in sh_try("ldd", str(binary)).splitlines():
        m = re.search(r"=> (/\S+)", ln)
        if m:
            out.add(Path(m.group(1)))
    return out


TITLE_RX = r'window title ".*0\.8192.*native'


def cmd_launch(args):
    out = Path(args.out)
    binary = (ROOT / args.binary).resolve()
    work = Path(tempfile.mkdtemp(prefix="launch-", dir=out if out.is_dir() else None))
    disp = Display(work)
    runs = {"cold": [], "warm": []}
    first_title = {"cold": [], "warm": []}
    files = lib_files(binary)
    evicted = 0
    try:
        warm_profile = work / "profile-warm"
        # Warm-up so that the caches the warm runs reuse exist (not counted).
        a = App(disp, binary, warm_profile)
        r = a.wait_line(TITLE_RX, 60)
        if r is None:
            sys.exit("launch: the warm-up run never showed the native lesson\n" + "\n".join(l for _, l in a.lines[-20:]))
        files |= mapped_files(a.tree())
        a.stop()
        time.sleep(1)
        for i in range(args.runs):
            # Cold: a fresh profile (empty store, no WebKit cache) and the binary, its libraries and
            # the mapped WebKit files evicted from the page cache (best effort, no root, not a reboot).
            evicted = evict(files)
            time.sleep(0.3)
            a = App(disp, binary, work / f"profile-cold-{i}")
            r = a.wait_line(TITLE_RX, 90)
            if r is None:
                sys.exit(f"launch: cold run {i} never showed the native lesson")
            runs["cold"].append(r[0] * 1000)
            ft = a.wait_line(r"window title", 1)
            first_title["cold"].append((ft[0] * 1000) if ft else None)
            a.stop()
            time.sleep(1)
        for i in range(args.runs):
            a = App(disp, binary, warm_profile)
            r = a.wait_line(TITLE_RX, 60)
            if r is None:
                sys.exit(f"launch: warm run {i} never showed the native lesson")
            runs["warm"].append(r[0] * 1000)
            ft = a.wait_line(r"window title", 1)
            first_title["warm"].append((ft[0] * 1000) if ft else None)
            a.stop()
            time.sleep(1)
    finally:
        disp.close()
        shutil.rmtree(work, ignore_errors=True)
    res = {
        "binary": args.binary,
        "definition": "from exec of dbus-run-session (the binary's parent) to the host log line 'window title ... 0.8192 ... native': the lesson has rendered its sine scene and the first native command has returned",
        "runs_ms": {k: [round(x, 1) for x in v] for k, v in runs.items()},
        "median_ms": {k: round(statistics.median(v), 1) for k, v in runs.items()},
        "cold_method": f"fresh profile; page cache of {evicted} files evicted with posix_fadvise(DONTNEED); not a reboot",
        "warm_method": "same profile as a finished warm-up run, files in the page cache",
        "includes_session_bus_start_s": "dbus-run-session start-up (about 10 ms) is inside the figure",
    }
    res["median_s"] = {k: v / 1000 for k, v in res["median_ms"].items()}
    dump(out, "launch", res)


def pss_kib(pid: int) -> int | None:
    try:
        m = re.search(r"^Pss:\s+(\d+) kB", Path(f"/proc/{pid}/smaps_rollup").read_text(), re.M)
        return int(m.group(1)) if m else None
    except OSError:
        return None


def cpu_ticks(pid: int) -> int:
    try:
        st = Path(f"/proc/{pid}/stat").read_text()
        f = st[st.rindex(")") + 2 :].split()
        return int(f[11]) + int(f[12])
    except OSError:
        return 0


def shot(disp: Display, path: Path):
    subprocess.run(
        ["import", "-window", "root", str(path)],
        env={**os.environ, "DISPLAY": disp.name, "XAUTHORITY": str(disp.auth)},
        check=True,
        capture_output=True,
    )


def cmd_pss(args):
    out = Path(args.out)
    binary = (ROOT / args.binary).resolve()
    work = Path(tempfile.mkdtemp(prefix="pss-", dir=out if out.is_dir() else None))
    disp = Display(work)
    idle_s = args.idle
    try:
        a = App(disp, binary, work / "profile")
        if a.wait_line(TITLE_RX, 90) is None:
            sys.exit("pss: the app never showed the native lesson")
        t_ready = time.monotonic()
        tree0 = a.tree()
        ticks0 = {p: cpu_ticks(p) for p in tree0}
        shots = []
        step = idle_s / 6
        for i in range(6):
            time.sleep(step)
            sp = work / f"idle-{i}.png"
            shot(disp, sp)
            shots.append(sp)
        # After the idle period: PSS of every process of the tree.
        elapsed = time.monotonic() - t_ready
        tree = a.tree()
        procs, unreadable = [], []
        for p in tree:
            k = pss_kib(p)
            if k is not None:
                procs.append({"pid": p, "comm": Path(f"/proc/{p}/comm").read_text().strip(), "pss_mib": k / 1024})
            else:
                unreadable.append(p)
        ticks1 = {p: cpu_ticks(p) for p in tree}
        hz = os.sysconf("SC_CLK_TCK")
        cpu_s = sum(max(0, ticks1.get(p, 0) - ticks0.get(p, 0)) for p in ticks1) / hz
        from PIL import Image, ImageChops

        diffs = []
        base = Image.open(shots[0]).convert("RGB")
        for sp in shots[1:]:
            im = Image.open(sp).convert("RGB")
            bbox = ImageChops.difference(base, im).getbbox()
            diffs.append(bbox is not None)
            base = im
        a.stop()
        other = sum(pss_kib(p) or 0 for p in [disp.xvfb.pid]) / 1024
    finally:
        disp.close()
        shutil.rmtree(work, ignore_errors=True)
    total = sum(x["pss_mib"] for x in procs)
    res = {
        "binary": args.binary,
        "idle_seconds": round(elapsed, 1),
        "processes": procs,
        "unreadable_pids": unreadable,
        "tree_pss_mib": round(total, 1),
        "xvfb_pss_mib_not_counted": round(other, 1),
        "idle_cpu_seconds_in_window": round(cpu_s, 2),
        "idle_screenshot_changes": sum(diffs),
        "idle_screenshot_pairs": len(diffs),
        "method": "sum of Pss in /proc/<pid>/smaps_rollup over the app and all its descendants (WebKitWebProcess, WebKitNetworkProcess), taken after the idle period; Xvfb and the session bus are not counted",
    }
    dump(out, "pss", res)


def cmd_profile_check(args):
    """The release binary keeps everything under the private XDG folders: with HOME pointing at an
    empty folder nothing is written there, and the store appears in the data folder."""
    out = Path(args.out)
    binary = (ROOT / args.binary).resolve()
    work = Path(tempfile.mkdtemp(prefix="prof-", dir=out if out.is_dir() else None))
    disp = Display(work)
    home = work / "home"
    home.mkdir()
    profile = work / "profile"
    try:
        a = App(disp, binary, profile, {"HOME": str(home)})
        if a.wait_line(TITLE_RX, 90) is None:
            sys.exit("profile-check: the release binary never showed the native lesson\n" + "\n".join(l for _, l in a.lines[-15:]))
        time.sleep(1.5)
        a.stop()
        stores = sorted(str(p.relative_to(profile)) for p in (profile / "data").rglob("*") if p.is_file() and ".sqlite" in p.name)
        stray = sorted(str(p.relative_to(home)) for p in home.rglob("*") if p.is_file())
        res = {"store_files": stores, "files_written_under_home": stray}
        print(f"profile-check: store {stores}; written under HOME: {stray or 'nothing'}")
        dump(out, "profile-check", res)
        if not stores:
            sys.exit("profile-check: no store file under the private data folder")
        if stray:
            sys.exit(f"profile-check: the release binary wrote outside its profile: {stray}")
    finally:
        disp.close()
        shutil.rmtree(work, ignore_errors=True)


def cmd_latency_native(args):
    out = Path(args.out)
    binary = (ROOT / args.binary).resolve()
    work = Path(tempfile.mkdtemp(prefix="lat-", dir=out if out.is_dir() else None))
    disp = Display(work)
    try:
        a = App(disp, binary, work / "profile", {"ATLAS_SMOKE_STORE": "perf", "ATLAS_SMOKE_EXIT_MS": "300"})
        r = a.wait_line(r'window title "smoke-perf (n=|failed)', 120)
        a.stop()
    finally:
        disp.close()
        shutil.rmtree(work, ignore_errors=True)
    if r is None:
        sys.exit("latency-native: no smoke-perf title\n")
    m = re.search(r'smoke-perf n=(\d+) raf_p50=([\d.]+) raf_p95=([\d.]+) paint_p50=([\d.]+) paint_p95=([\d.]+) paint_max=([\d.]+)', r[1])
    if not m:
        sys.exit(f"latency-native: {r[1]}")
    n, *vals = m.groups()
    res = {
        "binary": args.binary,
        "n": int(n),
        "raf_p50_ms": float(vals[0]),
        "raf_p95_ms": float(vals[1]),
        "paint_p50_ms": float(vals[2]),
        "paint_p95_ms": float(vals[3]),
        "paint_max_ms": float(vals[4]),
        "p95_ms": float(vals[3]),
        "method": "debug host build (the script exists only there); slider `input` events dispatched in the page, one change per frame, timed to the task after the frame it caused (rAF then a message); real WebKitGTK WebView under Xvfb with software rendering; the Rust side is not on this path",
    }
    dump(out, "latency-native", res)


def idle_tree_pss(disp: Display, binary: Path, profile: Path, rx: str, extra: dict, idle_s: float) -> dict:
    a = App(disp, binary, profile, extra)
    try:
        if a.wait_line(rx, 90) is None:
            raise SystemExit(f"experiments: {binary.name} never became ready")
        time.sleep(idle_s)
        procs, unreadable = {}, []
        for p in a.tree():
            k = pss_kib(p)
            if k is not None:
                procs[Path(f"/proc/{p}/comm").read_text().strip()] = k / 1024
            else:
                unreadable.append(p)
        return {
            "idle_s": idle_s,
            "processes": {k: round(v, 1) for k, v in procs.items()},
            "unreadable_pids": unreadable,
            "total_mib": round(sum(procs.values()), 1),
        }
    finally:
        a.stop()
        time.sleep(1)


def experiments_text(ref: float, empty: float, malloc: float, comp: float, target: float) -> str:
    """The conclusion under the experiments table, worked out from the numbers (nothing in it is
    fixed text that the numbers could contradict)."""
    share = ref - empty
    if empty >= target:
        floor = f"an empty window of this host alone needs {empty} MiB, which is not below the {target:.0f} MiB goal, so the goal cannot be met on this stack whatever Atlas does with its own share of {share:.1f} MiB ({share / ref:.0%} of the total)"
    else:
        floor = f"an empty window of this host needs {empty} MiB, which leaves {target - empty:.1f} MiB under the {target:.0f} MiB goal for Atlas, whose own share is {share:.1f} MiB ({share / ref:.0%} of the total)"
    dom = "the system WebView" if empty >= share else "Atlas itself"
    d_malloc = malloc - ref
    verdict_malloc = "which would bring the total under the goal" if malloc < target else "which does not bring the total under the goal"
    adopted = "it was not adopted because it changes the allocator for the whole host and does not change the verdict" if malloc >= target else "it is a candidate for adoption: it changes the allocator for the whole host"
    d_comp = comp - ref
    comp_text = "changed nothing measurable" if abs(d_comp) < max(2.0, 0.01 * ref) else f"changed the total by {d_comp:+.1f} MiB"
    return (
        f"Dominant contributor: {dom}. {floor[0].upper() + floor[1:]}. "
        f"The measured reversible change (glibc heap arenas) changed the total by {d_malloc:+.1f} MiB, {verdict_malloc}; {adopted}. "
        f"A WebKit compositing switch {comp_text} ({d_comp:+.1f} MiB)."
    )


def cmd_experiments(args):
    """Where does the idle memory go, and does a reversible change help? Same display, same idle time."""
    out = Path(args.out)
    app = (ROOT / args.binary).resolve()
    base = (ROOT / args.baseline).resolve()
    work = Path(tempfile.mkdtemp(prefix="exp-", dir=out if out.is_dir() else None))
    disp = Display(work)
    idle = args.idle
    cases = [
        ("Atlas release (reference)", app, TITLE_RX, {}),
        ("Empty WebView: same host, one static page, no Atlas UI, no commands", base, r'window title "baseline"', {}),
        ("Atlas + `MALLOC_ARENA_MAX=1 MALLOC_TRIM_THRESHOLD_=131072` (glibc heap, set before start)", app, TITLE_RX, {"MALLOC_ARENA_MAX": "1", "MALLOC_TRIM_THRESHOLD_": "131072"}),
        ("Atlas + `WEBKIT_DISABLE_COMPOSITING_MODE=1`", app, TITLE_RX, {"WEBKIT_DISABLE_COMPOSITING_MODE": "1"}),
    ]
    results = []
    try:
        for name, binary, rx, extra in cases:
            r = idle_tree_pss(disp, binary, work / f"p{len(results)}", rx, extra, idle)
            r["case"] = name
            results.append(r)
            print(f"perf: experiment {name}: {r['total_mib']} MiB {r['processes']}")
    finally:
        disp.close()
        shutil.rmtree(work, ignore_errors=True)
    ref, empty = results[0]["total_mib"], results[1]["total_mib"]
    target = TARGETS["idle_pss_mib"]
    malloc, comp = results[2]["total_mib"], results[3]["total_mib"]
    md = [
        f"Idle PSS of the whole process tree after {idle:.0f} s (same display and settings for every row), against an empty WebView of the same host:",
        "",
        "| Case | Host | WebKit network | WebKit web | Tree total (MiB) | Change vs Atlas |",
        "|---|---|---|---|---|---|",
    ]
    for r in results:
        pr = r["processes"]
        host = next((v for k, v in pr.items() if k.startswith(("atlas-desktop", "webview_basel"))), 0)
        net = next((v for k, v in pr.items() if k.startswith("WebKitNetwork")), 0)
        web = next((v for k, v in pr.items() if k.startswith("WebKitWebProc")), 0)
        md.append(f"| {r['case']} | {host} | {net} | {web} | {r['total_mib']} | {r['total_mib'] - ref:+.1f} |")
    md += ["", experiments_text(ref, empty, malloc, comp, target)]
    # An unreadable process would make a total too small: the caller of the report checks this.
    dump(out, "optimisations", {"idle_s": idle, "results": results, "markdown": "\n".join(md), "floor_mib": empty, "atlas_share_mib": round(ref - empty, 1)})


# ----------------------------------------------------------------------------- web (3 engines)

LAT_JS = r"""
() => new Promise((resolve) => {
  window.__lat = []; window.__order = window.__order || {};
  const ch = new MessageChannel();
  addEventListener('keydown', (e) => {
    if (e.target?.dataset?.testid !== 'scene-slider') return;
    const t0 = e.timeStamp;
    requestAnimationFrame(() => {
      const t1 = performance.now();
      ch.port1.onmessage = () => { window.__lat.push([t1 - t0, performance.now() - t0]); };
      ch.port2.postMessage(0);
    });
  }, true);
  resolve(true);
})
"""

ORDER_JS = r"""
() => {
  window.__order = { slider: null, title: null };
  const mark = (k) => { if (window.__order[k] === null) window.__order[k] = performance.now(); };
  const check = () => {
    if (document.querySelector('[data-testid=scene-slider]')) mark('slider');
    if (/= \d\.\d{4}/.test(document.title)) mark('title');
  };
  new MutationObserver(check).observe(document, { subtree: true, childList: true, characterData: true, attributes: true });
  check();
}
"""


def cmd_web(args):
    from playwright.sync_api import sync_playwright

    sys.path.insert(0, str(ROOT / "ui/tests/e2e"))
    from support import serve

    out = Path(args.out)
    dist = ROOT / args.dist
    httpd, url = serve(dist)
    res: dict = {"engines": {}, "dist": args.dist}
    with sync_playwright() as pw:
        for name in ("chromium", "firefox", "webkit"):
            b = getattr(pw, name).launch()
            ctx = b.new_context(viewport={"width": 1440, "height": 900}, reduced_motion="no-preference", bypass_csp=(name == "webkit"))
            page = ctx.new_page()
            page.add_init_script("(" + ORDER_JS.strip() + ")()")
            page.goto(url + "/?route=lesson", wait_until="load")
            page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=20000)
            slider = page.locator("[data-testid=scene-slider]")
            slider.wait_for(timeout=20000)
            page.wait_for_function("() => /\\d\\.\\d{4}/.test(document.title)", timeout=20000)
            order = page.evaluate("window.__order")
            page.evaluate(LAT_JS)
            slider.focus()
            n = args.changes + 4
            for i in range(n):
                page.keyboard.press("ArrowRight" if (i // 20) % 2 == 0 else "ArrowLeft")
                page.wait_for_function("n => window.__lat.length >= n", arg=i + 1, timeout=5000)
            lat = page.evaluate("window.__lat")[4:]
            raf = [x[0] for x in lat]
            paint = [x[1] for x in lat]
            # Idle: the scene draws and DOM mutations over 10 s without input.
            page.wait_for_timeout(1000)
            draws0 = page.get_attribute("[data-testid=scene-canvas]", "data-draws")
            page.evaluate(
                "() => { window.__mut = 0; window.__mo = new MutationObserver(m => { window.__mut += m.length }); "
                "window.__mo.observe(document, { subtree: true, childList: true, characterData: true, attributes: true });"
                "window.__frames = 0; const f = () => { window.__frames++; requestAnimationFrame(f) }; requestAnimationFrame(f) }"
            )
            page.wait_for_timeout(10000)
            draws1 = page.get_attribute("[data-testid=scene-canvas]", "data-draws")
            mut = page.evaluate("window.__mut")
            res["engines"][name] = {
                "version": b.version,
                "n": len(lat),
                "raf_p50_ms": round(pctl(raf, 0.5), 1),
                "raf_p95_ms": round(p95(raf), 1),
                "paint_p50_ms": round(pctl(paint, 0.5), 1),
                "paint_p95_ms": round(p95(paint), 1),
                "paint_max_ms": round(max(paint), 1),
                "slider_before_title": order["slider"] is not None and order["title"] is not None and order["slider"] <= order["title"],
                "slider_ms": order["slider"],
                "title_ms": order["title"],
                "idle_seconds": 10,
                "idle_scene_draws": (int(draws1) - int(draws0)) if draws0 is not None and draws1 is not None else None,
                "idle_dom_mutations": mut,
            }
            ctx.close()
            b.close()
    httpd.shutdown()
    res["method"] = (
        "release web bundle, headless engine at 1440x900, real key events (CDP/driver) on the focused lesson slider, "
        f"{args.changes} changes after 4 warm-up changes, each timed from the event timestamp to the task after the next frame (rAF then a message); "
        "idle: scene draws counter (data-draws) and DOM mutations over 10 s"
    )
    res["p95_ms"] = max(e["paint_p95_ms"] for e in res["engines"].values())
    dump(out, "web", res)


# ----------------------------------------------------------------------------- report


def verdict(ok: bool) -> str:
    return "PASS" if ok else "FAIL"


def sanity_problems(lat_n: dict, launch: dict, pss: dict, web: dict) -> list[str]:
    """A number from a broken measurement is worse than none: the data itself must be sound."""
    bad = []
    if lat_n.get("n", 0) < MIN_LATENCY_SAMPLES:
        bad.append(f"native latency has {lat_n.get('n', 0)} samples, at least {MIN_LATENCY_SAMPLES} are required")
    for name, e in web["engines"].items():
        if e.get("n", 0) < MIN_LATENCY_SAMPLES:
            bad.append(f"web latency in {name} has {e.get('n', 0)} samples, at least {MIN_LATENCY_SAMPLES} are required")
        if e.get("idle_scene_draws") is None:
            bad.append(f"idle scene draws in {name} were not measured (None)")
        if e.get("idle_dom_mutations") is None:
            bad.append(f"idle DOM mutations in {name} were not measured (None)")
    for cache in ("cold", "warm"):
        n = len(launch["runs_ms"].get(cache, []))
        if n != LAUNCH_RUNS:
            bad.append(f"launch: {n} {cache} runs, exactly {LAUNCH_RUNS} are required")
    bad += pss_problems(pss, "idle PSS")
    return bad


def pss_problems(m: dict, what: str, min_idle: float = IDLE_SECONDS_MIN) -> list[str]:
    """A tree measurement: long enough idle, both WebKit helpers present, every value read."""
    bad = []
    idle = m.get("idle_seconds", m.get("idle_s"))
    if idle is None or idle < min_idle:
        bad.append(f"{what}: idle period {idle} s, at least {min_idle:.0f} s are required")
    comms = list(m["processes"]) if isinstance(m["processes"], dict) else [p["comm"] for p in m["processes"]]
    values = list(m["processes"].values()) if isinstance(m["processes"], dict) else [p["pss_mib"] for p in m["processes"]]
    for need in WEBKIT_PROCESSES:
        if not any(c.startswith(need) for c in comms):
            bad.append(f"{what}: no {need} process in the tree {comms}")
    if any(v is None or v <= 0 for v in values):
        bad.append(f"{what}: a process has no PSS value ({values})")
    if m.get("unreadable_pids"):
        bad.append(f"{what}: PSS of processes {m['unreadable_pids']} could not be read")
    return bad


def floor_verdict(pss_total: float, opt: dict | None) -> tuple[bool, str]:
    """Owner decision of 2026-12-18 (D-72). Returns (accepted, text). The goal (< 150 MiB) is met
    outright, or it is missed because of the system WebKitGTK floor and all three conditions hold:
    (1) Atlas's own share over the empty WebView, measured in the same run after the same idle
    time (at least 60 s), is within ATLAS_ADDON_LIMIT_MIB; (2) the baseline was measured: both
    WebKit processes present, no value missing; (3) the profile and the experiments are published."""
    goal = TARGETS["idle_pss_mib"]
    if pss_total < goal:
        return True, "goal met"
    why = []
    if opt is None or len(opt.get("results", [])) < 4 or not opt.get("markdown"):
        return False, f"goal < {goal:.0f} MiB missed and the profile and experiments are not published (condition 3)"
    atlas, base = opt["results"][0], opt["results"][1]
    for label, r in (("Atlas", atlas), ("baseline", base)):
        why += pss_problems(r, f"experiments {label} row", IDLE_SECONDS_MIN)
    if atlas.get("idle_s") != base.get("idle_s"):
        why.append(f"the baseline idle ({base.get('idle_s')} s) differs from Atlas's ({atlas.get('idle_s')} s)")
    addon = atlas["total_mib"] - base["total_mib"]
    if addon > ATLAS_ADDON_LIMIT_MIB:
        why.append(f"Atlas's own share over the empty WebView is {addon:.1f} MiB, more than {ATLAS_ADDON_LIMIT_MIB} MiB (condition 1)")
    if why:
        return False, f"goal < {goal:.0f} MiB missed and the floor excuse does not hold: " + "; ".join(why)
    return True, (
        f"goal < {goal:.0f} MiB missed: system WebKitGTK floor (empty WebView of the same host {base['total_mib']:.1f} MiB after "
        f"{base['idle_s']:.0f} s; Atlas adds {addon:.1f} MiB, limit {ATLAS_ADDON_LIMIT_MIB} MiB)"
    )


def cmd_report(args):
    out = Path(args.out)
    env, sizes, launch, pss = (load(out, n) for n in ("env", "sizes", "launch", "pss"))
    lat_n, web = load(out, "latency-native"), load(out, "web")
    opt = load(out, "optimisations")
    missing = [n for n, v in (("env", env), ("sizes", sizes), ("launch", launch), ("pss", pss), ("latency-native", lat_n), ("web", web)) if v is None]
    if missing:
        sys.exit(f"report: missing measurements: {missing}")
    # Unsound data stops the report before any number is formatted: nothing is concluded from it.
    problems = sanity_problems(lat_n, launch, pss, web)
    if problems:
        Path(args.md).write_text("FAIL\n\n# Performance, stage 06\n\nThe measurement data is not sound:\n\n" + "\n".join(f"- {p}" for p in problems) + "\n")
        for p in problems:
            print(f"perf: FAIL  measurement data check: {p}")
        sys.exit(f"perf: {len(problems)} problem(s) in the measurement data (see {args.md})")
    rows = []

    def row(name, value, unit, target, ok, note=""):
        rows.append((name, value, unit, target, verdict(ok), note))

    row("Download (largest package: web demo tar.gz, release binary tar.gz, .deb)", f"{sizes['download_mib']:.2f}", "MiB", f"< {TARGETS['download_mib']}", sizes["download_mib"] < TARGETS["download_mib"])
    row("Core WASM, gzip", f"{sizes['core_wasm']['gzip_mib']:.2f}", "MiB", f"<= {TARGETS['core_wasm_gzip_mib']}", sizes["core_wasm"]["gzip_mib"] <= TARGETS["core_wasm_gzip_mib"])
    row("Launch to first usable lesson, median of 5, cold", f"{launch['median_s']['cold']:.3f}", "s", f"< {TARGETS['launch_median_s']}", launch["median_s"]["cold"] < TARGETS["launch_median_s"])
    row("Launch to first usable lesson, median of 5, warm", f"{launch['median_s']['warm']:.3f}", "s", f"< {TARGETS['launch_median_s']}", launch["median_s"]["warm"] < TARGETS["launch_median_s"])
    floor_ok, floor_text = floor_verdict(pss["tree_pss_mib"], opt)
    if floor_ok and pss["tree_pss_mib"] >= TARGETS["idle_pss_mib"]:
        rows.append(("Idle PSS, whole process tree, after 60 s", f"{pss['tree_pss_mib']:.1f}", "MiB", f"< {TARGETS['idle_pss_mib']}", f"MISSED, accepted: {floor_text}", "owner decision of 2026-12-18 (D-72); the absolute number stays published"))
    else:
        row("Idle PSS, whole process tree, after 60 s", f"{pss['tree_pss_mib']:.1f}", "MiB", f"< {TARGETS['idle_pss_mib']}", floor_ok, floor_text if not floor_ok else "")
    row("p95 input to next frame, native WebKitGTK (debug host)", f"{lat_n['p95_ms']:.1f}", "ms", f"< {TARGETS['latency_p95_ms']}", lat_n["p95_ms"] < TARGETS["latency_p95_ms"])
    for name, e in web["engines"].items():
        row(f"p95 input to next frame, web build in {name} {e['version']}", f"{e['paint_p95_ms']:.1f}", "ms", f"< {TARGETS['latency_p95_ms']}", e["paint_p95_ms"] < TARGETS["latency_p95_ms"])
    idle_ok = pss["idle_screenshot_changes"] == 0 and all(e["idle_scene_draws"] == 0 and e["idle_dom_mutations"] == 0 for e in web["engines"].values())
    rows.append(("Idle redraws (native screenshots that changed; web scene draws and DOM mutations)", f"{pss['idle_screenshot_changes']}/{pss['idle_screenshot_pairs']}; " + ", ".join(f"{n}: {e['idle_scene_draws']} draws, {e['idle_dom_mutations']} mutations" for n, e in web["engines"].items()), "count", "0", verdict(idle_ok), "no numeric target in TESTING.md; reported against the stage 04 rule of no idle drawing"))
    failed = [r for r in rows if r[4] == "FAIL"]

    md = []
    w = md.append
    w(f"{'PASS' if not failed else 'FAIL'}")
    w("")
    w("# Performance, stage 06")
    w("")
    w("Measured by `automation/lib/perf_06.py` (raw numbers in `out/06/perf/*.json`). Targets are the initial engineering goals of reference/TESTING.md for a ThinkPad T15 class machine; they are goals, not requirements.")
    w("")
    w("## Equipment and build")
    w("")
    w("| Item | Value |")
    w("|---|---|")
    for k, v in (
        ("OS", f"{env['os']} (kernel {env['kernel']})"),
        ("CPU", f"{env['cpu']}, {env['cpu_threads']} threads, governor {env['cpu_governor']}"),
        ("Memory", f"{env['ram_mib']} MiB"),
        ("Power", "; ".join(env["power"].values())),
        ("Display", env["display"]),
        ("WebKitGTK", env["webkitgtk"]),
        ("Browsers (Playwright)", ", ".join(f"{k} {v}" for k, v in (env["playwright_browsers"] or {}).items())),
        ("Toolchain", f"{env['rustc']}; {env['cargo']}; node {env['node']}"),
        ("Release profile", env["build_flags"]["release_profile"]),
        ("Release build", env["build_flags"]["release_command"]),
        ("WASM build", env["build_flags"]["web_wasm"]),
        ("RUSTFLAGS", env["build_flags"]["RUSTFLAGS"]),
        ("Source", f"git `{env['git_head'][:12]}`, tracked files {'modified' if env['tree_dirty_tracked_files'] else 'clean'}, source hash sha256 `{env['source_hash_sha256']}`"),
        ("Measured", env["measured_at"]),
    ):
        w(f"| {k} | {v} |")
    w("")
    w("This is not a ThinkPad T15 and not a real display: the numbers say how the app behaves here, not on the target hardware.")
    w("")
    w("## Result against the goals")
    w("")
    w("| Measurement | Value | Unit | Goal | Result | Note |")
    w("|---|---|---|---|---|---|")
    for r in rows:
        w("| " + " | ".join(str(x) for x in r) + " |")
    w("")
    w("## Artifact sizes (MiB)")
    w("")
    w("| Artifact | Size |")
    w("|---|---|")
    w(f"| Web demo bundle, raw ({sizes['web_dist']['files']} files) | {sizes['web_dist']['raw_mib']:.2f} |")
    w(f"| Web demo bundle, each file gzip | {sizes['web_dist']['gzip_per_file_mib']:.2f} |")
    w(f"| Web demo as one tar.gz | {sizes['web_demo_tar_gz_mib']:.2f} |")
    w(f"| Core WASM `{sizes['core_wasm']['file']}`, raw | {sizes['core_wasm']['raw_mib']:.2f} |")
    w(f"| Core WASM, gzip -9 | {sizes['core_wasm']['gzip_mib']:.2f} |")
    w(f"| Release binary `{sizes['release_binary']['path']}`, installed (raw) | {sizes['release_binary']['raw_mib']:.2f} |")
    w(f"| Release binary, tar.gz (compressed) | {sizes['release_binary']['tar_gz_mib']:.2f} |")
    if sizes["deb_package"]:
        d = sizes["deb_package"]
        w(f"| `.deb` package `{d['file']}`, compressed | {d['compressed_mib']:.2f} |")
        w(f"| `.deb` package, installed | {d['installed_mib']:.2f} |")
    else:
        w("| `.deb` package | not built in this run |")
    w(f"| AppImage | {'%.2f' % sizes['appimage']['mib'] if sizes['appimage'] else 'not built (needs the AppImage tooling download); not covered'} |")
    w(f"| Optional model weights | {sizes['model_weights_mib']:.1f} (none ship with Atlas) |")
    w(f"| System runtime (WebKitGTK, GTK, glibc) | listed separately, not in any size above: {sizes['notes']['system_runtime']} |")
    w("")
    w("## Launch (5 fresh processes each)")
    w("")
    w(f"Definition: {launch['definition']}.")
    w("")
    w("| Cache | Runs (ms) | Median (ms) |")
    w("|---|---|---|")
    for k in ("cold", "warm"):
        w(f"| {k} | {', '.join(str(x) for x in launch['runs_ms'][k])} | {launch['median_ms'][k]} |")
    w("")
    w(f"Cold: {launch['cold_method']}. Warm: {launch['warm_method']}.")
    w("")
    w("## Idle memory and redraws (native, release binary)")
    w("")
    w("| Process | PSS (MiB) |")
    w("|---|---|")
    for p in pss["processes"]:
        w(f"| {p['comm']} ({p['pid']}) | {p['pss_mib']:.1f} |")
    w(f"| **tree total** | **{pss['tree_pss_mib']:.1f}** |")
    w("")
    w(f"{pss['method']}. Idle period {pss['idle_seconds']} s; CPU time of the tree during it {pss['idle_cpu_seconds_in_window']} s; {pss['idle_screenshot_changes']} of {pss['idle_screenshot_pairs']} successive screenshots of the display differed. Xvfb itself used {pss['xvfb_pss_mib_not_counted']} MiB (not counted).")
    w("")
    w("## Input to next frame")
    w("")
    w("| Where | n | rAF p50 / p95 (ms) | Painted p50 / p95 / max (ms) |")
    w("|---|---|---|---|")
    w(f"| native WebKitGTK (debug host) | {lat_n['n']} | {lat_n['raf_p50_ms']} / {lat_n['raf_p95_ms']} | {lat_n['paint_p50_ms']} / {lat_n['paint_p95_ms']} / {lat_n['paint_max_ms']} |")
    for name, e in web["engines"].items():
        w(f"| web build, {name} {e['version']} | {e['n']} | {e['raf_p50_ms']} / {e['raf_p95_ms']} | {e['paint_p50_ms']} / {e['paint_p95_ms']} / {e['paint_max_ms']} |")
    w("")
    w(f"Native: {lat_n['method']}.")
    w("")
    w(f"Web: {web['method']}.")
    w("")
    w("In the web build the slider was in the page before the title showed the sample: " + ", ".join(f"{n} {'yes' if e['slider_before_title'] else 'NO'}" for n, e in web["engines"].items()) + ". The native launch figure ends at the title, so it is at or after the moment the slider could be used.")
    w("")
    if opt:
        w("## Optimisations tried (before and after)")
        w("")
        w(opt["markdown"])
        w("")
    w("## Not measured here")
    w("")
    w("- A real display with a GPU compositor (Wayland or X11 with hardware drawing): everything above ran under Xvfb with software rendering.")
    w("- A cold start after a reboot: only the page cache of the app's own files was evicted.")
    w("- Windows and macOS, a physical ThinkPad, battery operation.")
    w("- Native latency on the release host: the measuring script is compiled into debug builds only, so it ran on the debug host (the path is the WebView, not Rust).")
    Path(args.md).write_text("\n".join(md) + "\n")
    print(f"perf: wrote {args.md}")
    for r in rows:
        print(f"perf: {r[4]}  {r[0]} = {r[1]} {r[2]} (goal {r[3]})")
    if failed:
        sys.exit(f"perf: {len(failed)} measurement(s) miss their goal (out/performance.md)")


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("env", "sizes", "launch", "pss", "profile-check", "latency-native", "experiments", "web", "report"):
        p = sub.add_parser(name)
        p.add_argument("out")
        if name == "sizes":
            p.add_argument("--dist", default="ui/dist")
            p.add_argument("--release", default="target/release/atlas-desktop")
        if name in ("launch", "pss", "profile-check", "latency-native", "experiments"):
            p.add_argument("--binary", required=True)
        if name == "experiments":
            p.add_argument("--baseline", required=True)
            p.add_argument("--idle", type=float, default=60.0)
        if name == "launch":
            p.add_argument("--runs", type=int, default=5)
        if name == "pss":
            p.add_argument("--idle", type=float, default=60.0)
        if name == "web":
            p.add_argument("--dist", default="ui/dist")
            p.add_argument("--changes", type=int, default=120)
        if name == "report":
            p.add_argument("--md", default="out/performance.md")
    args = ap.parse_args()
    {
        "env": cmd_env,
        "sizes": cmd_sizes,
        "launch": cmd_launch,
        "pss": cmd_pss,
        "profile-check": cmd_profile_check,
        "latency-native": cmd_latency_native,
        "experiments": cmd_experiments,
        "web": cmd_web,
        "report": cmd_report,
    }[args.cmd](args)


if __name__ == "__main__":
    main()

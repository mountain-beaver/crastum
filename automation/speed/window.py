#!/usr/bin/env python3
"""window.py <desktop program> <shim.so> <work dir>: one start of the real window with a new profile
on a private X display, without a graphics card. Prints the metrics of window.js as one JSON object."""
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
BUS = ('<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" '
       '"http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd"><busconfig><type>session</type>'
       '<listen>unix:tmpdir=/tmp</listen><auth>EXTERNAL</auth><policy context="default">'
       '<allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>')


def display():
    read, write = os.pipe()
    server = subprocess.Popen(["Xvfb", "-displayfd", str(write), "-screen", "0", "1440x900x24", "-nolisten", "tcp"],
                              pass_fds=[write], stderr=subprocess.DEVNULL)
    os.close(write)
    return server, ":" + os.read(read, 20).decode().strip()


def environment(work, runtime, disp, shim, log, probe):
    """A throwaway profile: nothing of the owner's session or data is visible to the program."""
    hidden = ("WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "ATLAS_DATA_DIR", "XAUTHORITY")
    env = {k: v for k, v in os.environ.items() if k not in hidden}
    profile = work / "profile"
    for name, sub in (("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "dataroot"), ("XDG_CACHE_HOME", "cache"), ("CRASTUM_DATA_DIR", "data")):
        (profile / sub).mkdir(parents=True)
        env[name] = str(profile / sub)
    env.update(DISPLAY=disp, GDK_BACKEND="x11", XDG_RUNTIME_DIR=runtime, NO_AT_BRIDGE="1", WEBKIT_DISABLE_DMABUF_RENDERER="1",
               LIBGL_ALWAYS_SOFTWARE="1", PERF_OUT=str(log), PERF_JS=str(probe), SPEED_SHIM=str(shim))
    return env


def probe_of(work):
    """SPEED_INJECT names a script put in front of the probe: how to prove that a slowdown is caught."""
    inject = os.environ.get("SPEED_INJECT")
    if not inject:
        return HERE / "window.js"
    both = work / "probe.js"
    both.write_text(Path(inject).read_text() + (HERE / "window.js").read_text())
    return both


def watch(program, log, seconds=60):
    """Runs the program until the probe says done. Returns the start time and the host's lines."""
    lines, started = [], time.time()
    def read():
        for line in program.stdout:
            lines.append(((time.time() - started) * 1e3, line))
    threading.Thread(target=read, daemon=True).start()
    while time.time() < started + seconds and '"name":"done"' not in log.read_text():
        time.sleep(0.05)
    os.killpg(program.pid, signal.SIGTERM)
    try:
        program.wait(5)
    except subprocess.TimeoutExpired:
        os.killpg(program.pid, signal.SIGKILL)
    return started, lines


def metrics(log, started, lines):
    """The probe's numbers, plus the start measured from the start of the process."""
    got = {}
    for line in log.read_text().splitlines():
        d = json.loads(line)
        got[d.pop("name")] = d
    if "error" in got or "speed" not in got or "start" not in got:
        raise SystemExit(f"window probe: {got.get('error', 'no result')}; see {log}")
    start = got["start"]
    offset = start["timeOrigin"] - started * 1e3
    fcp = dict(start["paints"]).get("first-contentful-paint")
    out = got["speed"] | {"start.ready_ms": round(offset + start["shell_painted_ms"])}
    if fcp is not None:
        out["start.first_paint_ms"] = round(offset + fcp)
    store = next((at for at, line in lines if "store ready" in line), None)
    if store is not None:
        out["start.store_ready_ms"] = round(store, 1)
    return out


def main(binary, shim, work):
    if list(Path("/dev").glob("nvidia*")):
        raise SystemExit("refused: the window would open the real driver; bubblewrap is needed to hide it")
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    log, bus = work / "probe.log", work / "bus.conf"
    log.write_text("")
    bus.write_text(BUS)
    server, disp = display()
    with tempfile.TemporaryDirectory(prefix="speed-") as runtime:
        env = environment(work, runtime, disp, shim, log, probe_of(work))
        command = ["dbus-run-session", f"--config-file={bus}", "--", "env", f"LD_PRELOAD={shim}", str(binary)]
        program = subprocess.Popen(command, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, start_new_session=True)
        try:
            started, lines = watch(program, log)
        finally:
            server.terminate()
    print(json.dumps(metrics(log, started, lines)))


if __name__ == "__main__":
    main(*(Path(a).resolve() for a in sys.argv[1:4]))

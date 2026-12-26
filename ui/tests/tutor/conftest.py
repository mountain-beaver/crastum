"""Fixtures of the stage 05ui browser suite.

Two targets, both driven through real controls in Chromium, Firefox and WebKit:

- the web build (`ui/dist`, WASM core and local tutor, browser storage), served as in the
  stage 02 suite;
- the desktop bundle (`out/05ui/dist-desktop`) served by the fixture host
  (`target/debug/examples/fixture_host`, desktop/examples/fixture_host.rs), which runs the
  real host command functions on a disposable SQLite store; the page gets
  `window.__TAURI_INTERNALS__` from `ipc_shim.js`. Models are the loopback fixture model
  server of `fixture_model.py` (never the network).

Run from the repository root inside the dev shell after building both bundles and the host:

    pnpm --dir ui run build
    pnpm --dir ui exec vite build --mode desktop --outDir ../out/05ui/dist-desktop --emptyOutDir
    cargo build -p atlas-desktop --example fixture_host
    python -m pytest ui/tests/tutor -n 9 --dist load --runs out/05ui/runs

Every test that talks to the fixture host keeps its data folder (store, WAL, backup export)
and DOM dumps under `--runs/<test>/`; the gate's leak scan reads them all.

The host never sees the programs of this computer: its `PATH` is `--runs/<test>/bin` (empty
unless a test puts a fake program there) and its `HOME` a folder beside it. Ollama is the one
thing it cannot hide: the host always probes its default loopback address.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import threading
from pathlib import Path

import pytest
from playwright.sync_api import sync_playwright

HERE = Path(__file__).parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "e2e"))
from support import DIST, ROOT, Guard, serve  # noqa: E402

import fixture_model  # noqa: E402

CANARY_KEY = "ATLAS-CANARY-KEY-7f3a9c"
# CRASTUM_DESKTOP_DIST, CRASTUM_FIXTURE_HOST: a build in another folder, as CRASTUM_UI_DIST does.
DESKTOP_DIST = Path(os.environ.get("CRASTUM_DESKTOP_DIST") or ROOT / "out" / "05ui" / "dist-desktop").resolve()
HOST_BIN = Path(os.environ.get("CRASTUM_FIXTURE_HOST") or ROOT / "target" / "debug" / "examples" / "fixture_host").resolve()
SHIM = (HERE / "ipc_shim.js").read_text()
FIXTURES = HERE / "fixtures"


def pytest_addoption(parser):
    try:
        parser.addoption("--runs", default="out/05ui/runs", help="folder for stores, backups and DOM dumps")
    except ValueError:
        pass  # already registered by another suite's conftest collected in the same run


@pytest.fixture(scope="session")
def runs_root(request) -> Path:
    p = Path(request.config.getoption("--runs")).resolve()
    p.mkdir(parents=True, exist_ok=True)
    return p


@pytest.fixture
def run_dir(runs_root, request) -> Path:
    name = re.sub(r"[^A-Za-z0-9_.-]+", "_", request.node.name)
    d = runs_root / name
    d.mkdir(parents=True, exist_ok=True)
    return d


@pytest.fixture(scope="session")
def web_origin():
    assert (DIST / "index.html").is_file(), "build the web bundle first: pnpm --dir ui run build"
    httpd, url = serve(DIST)
    yield url
    httpd.shutdown()


@pytest.fixture(scope="session")
def playwright_instance():
    with sync_playwright() as pw:
        yield pw


_browsers: dict = {}


@pytest.fixture(scope="session")
def launch(playwright_instance):
    def get(name: str):
        if name not in _browsers:
            _browsers[name] = getattr(playwright_instance, name).launch()
        return _browsers[name]

    yield get
    for b in _browsers.values():
        b.close()
    _browsers.clear()


class Model:
    """The loopback fixture model server of one test."""

    def __init__(self, key: str | None):
        self.srv, self.state, self.origin = fixture_model.start(key)

    @property
    def endpoint(self) -> str:
        return self.origin + "/v1"

    def script(self, *steps: dict):
        with self.state.lock:
            self.state.queue.extend(steps)

    def requests(self) -> list[dict]:
        with self.state.lock:
            return list(self.state.requests)

    def asked(self) -> list[dict]:
        """What was sent for the learner: everything but the naming of a new topic."""
        return [r for r in self.requests() if not fixture_model.is_label(r["user"])]

    def labels(self) -> list[dict]:
        """The requests that name a new topic (`topic_label`)."""
        return [r for r in self.requests() if fixture_model.is_label(r["user"])]

    def close(self):
        self.srv.shutdown()


@pytest.fixture
def model():
    """A fixture model that requires the planted canary key."""
    m = Model(CANARY_KEY)
    yield m
    m.close()


@pytest.fixture
def open_model():
    """A fixture model without a key (a local server)."""
    m = Model(None)
    yield m
    m.close()


class Host:
    """One fixture host process on a disposable data folder."""

    def __init__(self, data: Path, pdf: Path | None, log: Path, program: Path | None = None,
                 dist: Path = DESKTOP_DIST, env_extra: dict[str, str] | None = None, connect: bool = False):
        assert HOST_BIN.is_file(), "build it first: cargo build -p atlas-desktop --example fixture_host"
        assert (dist / "index.html").is_file(), f"build the desktop bundle into {dist.relative_to(ROOT)} first"
        data.mkdir(parents=True, exist_ok=True)
        args = [str(HOST_BIN), "--dist", str(dist), "--data", str(data)]
        if pdf is not None:
            args += ["--pdf", str(pdf)]
        if program is not None:
            args += ["--program", str(program)]
        if connect:  # signed-in programs connect themselves, as in the app
            args += ["--connect", "found"]
        self.data = data
        self.log = open(log, "a")
        env = {k: v for k, v in os.environ.items() if not k.startswith("ATLAS_")}
        bin_dir, home = data.parent / "bin", data.parent / "home"
        bin_dir.mkdir(exist_ok=True)
        home.mkdir(exist_ok=True)
        env.update(PATH=str(bin_dir), HOME=str(home), **(env_extra or {}))
        self.proc = subprocess.Popen(args, stdout=subprocess.PIPE, stderr=self.log, text=True, env=env)
        line = self.proc.stdout.readline().strip()
        m = re.fullmatch(r"fixture-host listening (http://127\.0\.0\.1:\d+)", line)
        assert m, f"fixture host did not start: {line!r}"
        self.origin = m.group(1)
        threading.Thread(target=self._drain, daemon=True).start()

    def _drain(self):
        for line in self.proc.stdout:
            self.log.write(line)

    def stop(self):
        if self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(10)
            except subprocess.TimeoutExpired:
                self.proc.kill()
        self.log.close()


@pytest.fixture
def host_factory(run_dir):
    hosts: list[Host] = []

    def start(pdf: Path | None = None, program: Path | None = None, connect: bool = False) -> Host:
        h = Host(run_dir / "data", pdf, run_dir / "fixture-host.log", program, connect=connect)
        hosts.append(h)
        return h

    yield start
    for h in hosts:
        h.stop()


def fake_program(bin_dir: Path, name: str, script: str) -> Path:
    """An executable shell script standing in for an installed program (builtins only: the
    host runs it with a `PATH` that has nothing else)."""
    bin_dir.mkdir(parents=True, exist_ok=True)
    path = bin_dir / name
    path.write_text("#!/bin/sh\n" + script)
    path.chmod(0o755)
    return path


@pytest.fixture
def host(host_factory):
    return host_factory(FIXTURES / "sample.pdf")


def open_desktop(browser, host: Host, *, viewport=(1440, 900), route=None):
    """The desktop bundle on the fixture host, with the IPC shim. Returns (context, page, guard)."""
    ctx = browser.new_context(viewport={"width": viewport[0], "height": viewport[1]}, reduced_motion="reduce")
    ctx.add_init_script(f"window.__ATLAS_FIXTURE_HOST__ = {json.dumps(host.origin)};")
    ctx.add_init_script(SHIM)
    page = ctx.new_page()
    guard = Guard(host.origin)
    guard.attach(page)
    page.goto(f"{host.origin}/?route={route or 'lesson'}", wait_until="load")
    page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=20000)
    return ctx, page, guard


def dump(page, run_dir: Path, name: str):
    """Keeps the DOM for the gate's leak scan."""
    (run_dir / f"{name}.dom.html").write_text(page.content())


def note_planted(run_dir: Path, where: str):
    """Records that a canary key was planted (the marker never contains the key)."""
    with open(run_dir / "planted.txt", "a") as f:
        f.write(f"planted canary key in {where}\n")

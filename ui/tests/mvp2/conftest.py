"""Fixtures of the `mvp2` release suite: the five checks of the 5-minute delight test
(docs/mvp-v2/PRODUCT_SPEC.md, section 7) on the bundle that ships.

The page is `ui/dist-app`, the interface `./crastum` and the release builds embed, served by
the fixture host (desktop/examples/fixture_host.rs): the real host commands on a disposable
SQLite store. The model is the loopback fixture model server; nothing reaches the network.

Run from the repository root inside the dev shell:

    pnpm --dir ui run build:app
    cargo build -p atlas-desktop --example fixture_host
    python -m pytest ui/tests/mvp2 -n 9 --dist load --runs <new folder>

Every test keeps its data folder, the host's log and its screenshots under `--runs/<test>/`.
"""

from __future__ import annotations

import importlib.util
import os
import sys
from pathlib import Path

import pytest

HERE = Path(__file__).parent
TUTOR = HERE.parent / "tutor"
for folder in (TUTOR, HERE.parent / "e2e", HERE):
    sys.path.insert(0, str(folder))


def _load_tutor_conftest():
    """The host, the model and the browsers are those of the `tutor` suite. Its module is
    loaded under its own name: `conftest` is this file."""
    spec = importlib.util.spec_from_file_location("tutor_conftest", TUTOR / "conftest.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules["tutor_conftest"] = module
    spec.loader.exec_module(module)
    return module


base = _load_tutor_conftest()

# CRASTUM_APP_DIST: a build in another folder, so that a run does not depend on the shared one.
APP_DIST = Path(os.environ.get("CRASTUM_APP_DIST") or base.ROOT / "ui" / "dist-app").resolve()

pytest_addoption = base.pytest_addoption
runs_root = base.runs_root
run_dir = base.run_dir
playwright_instance = base.playwright_instance
launch = base.launch
open_model = base.open_model


@pytest.fixture
def host_factory(run_dir):
    """Starts the host on the test's data folder. A second call after `stop()` is a restart
    of the app: a new process and a new origin on the same data. `days_later` moves the clock
    of the host forward (a debug-build hook)."""
    hosts: list = []

    def start(days_later: int = 0):
        clock = {"ATLAS_SMOKE_CLOCK_MS": str(days_later * 86_400_000)} if days_later else None
        h = base.Host(run_dir / "data", None, run_dir / "fixture-host.log", dist=APP_DIST, env_extra=clock)
        hosts.append(h)
        return h

    yield start
    for h in hosts:
        h.stop()


@pytest.fixture
def host(host_factory):
    return host_factory()

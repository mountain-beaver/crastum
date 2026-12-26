"""Fixtures for the stage 02 behavioural suite: the web build on the real core (WASM) and its
browser store, driven through real controls. Run from the repository root inside the dev shell:

    pnpm --dir ui run build
    python -m pytest ui/tests/core -n 9 --dist load --shots out/02

Shares the server and helpers of the D2 suite (ui/tests/e2e/support.py).
"""

from __future__ import annotations

import sys
from pathlib import Path

import pytest
from playwright.sync_api import sync_playwright

sys.path.insert(0, str(Path(__file__).parent))
sys.path.insert(0, str(Path(__file__).parent.parent / "e2e"))
from support import DIST, serve  # noqa: E402


def pytest_addoption(parser):
    parser.addoption("--shots", default="out/02", help="directory for screenshots")


@pytest.fixture(scope="session")
def shots(request) -> Path:
    p = Path(request.config.getoption("--shots")).resolve()
    p.mkdir(parents=True, exist_ok=True)
    return p


@pytest.fixture(scope="session")
def origin():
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

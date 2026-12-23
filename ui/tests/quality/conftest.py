"""Fixtures for the stage 06 suite (quality): the port fault states U5 to U7, the full
accessibility pass, and the behavioural matrix over seven viewports and three engines.
Run from the repository root inside the dev shell:

    pnpm --dir ui run build
    pnpm --dir ui exec vite build --mode e2e --outDir ../out/06/dist-fault --emptyOutDir
    python -m pytest ui/tests/quality -n 9 --dist load -p no:cacheprovider --shots out/06

`origin` serves the release web bundle (ui/dist); `fault_origin` serves the test build with
the `?atlas_fault=` hook (out/06/dist-fault), which no release bundle contains.
"""

from __future__ import annotations

import importlib.util
import json
import sys
from pathlib import Path

import pytest

HERE = Path(__file__).parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE.parent / "e2e"))
sys.path.insert(0, str(HERE.parent / "core"))

import support  # noqa: E402
from support import THEME_KEY, Guard, seed_script, serve  # noqa: E402

_spec = importlib.util.spec_from_file_location("e2e_conftest", HERE.parent / "e2e" / "conftest.py")
_e2e = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_e2e)

origin = _e2e.origin
playwright_instance = _e2e.playwright_instance
launch = _e2e.launch
make_seed = _e2e.make_seed


def pytest_addoption(parser):
    parser.addoption("--shots", default="out/06", help="directory for screenshots")
    parser.addoption("--fault-dist", default="out/06/dist-fault", help="the test build with the fault hook")


@pytest.fixture(scope="session")
def shots(request) -> Path:
    p = Path(request.config.getoption("--shots")).resolve() / "quality"
    p.mkdir(parents=True, exist_ok=True)
    return p


@pytest.fixture(scope="session")
def fault_origin(request):
    dist = (ROOT / request.config.getoption("--fault-dist")).resolve()
    assert (dist / "index.html").is_file(), "build the test bundle first: vite build --mode e2e (see this file)"
    httpd, url = serve(dist)
    yield url
    httpd.shutdown()


@pytest.fixture(scope="session", autouse=True)
def seed(launch, origin):
    support.SEED = make_seed(launch("chromium"), origin)
    yield support.SEED
    support.SEED = None


def open_page(browser, base, path="", *, viewport=(1440, 900), theme=None, reduced_motion="reduce",
              touch=False, seeded=True, init_script=None, device_scale_factor=1):
    """New context and page at `base/path` (path may carry a query), with the seed. Returns
    (context, page, guard). The production CSP stays on except in WebKit, which refuses the
    stylesheet axe adds (review 04ui S7)."""
    ctx = browser.new_context(
        viewport={"width": viewport[0], "height": viewport[1]},
        reduced_motion=reduced_motion,
        has_touch=touch,
        is_mobile=touch and browser.browser_type.name != "firefox",
        bypass_csp=browser.browser_type.name == "webkit",
        device_scale_factor=device_scale_factor,
    )
    if seeded:
        ctx.add_init_script(seed_script())
    if theme is not None:
        ctx.add_init_script(f"try{{localStorage.setItem({json.dumps(THEME_KEY)},{json.dumps(theme)})}}catch(e){{}}")
    if init_script:
        ctx.add_init_script(init_script)
    page = ctx.new_page()
    guard = Guard(base)
    guard.attach(page)
    page.goto(f"{base}/{path}", wait_until="load")
    page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=15000)
    return ctx, page, guard

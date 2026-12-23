"""Fixtures for the stage 04 UI suite: the web build on the real core (WASM) and its browser
store, driven through real controls in three engines. Run from the repository root inside the
dev shell:

    pnpm --dir ui run build
    python -m pytest ui/tests/learning -n 9 --dist load --shots out/04ui

The starting state is the D2 seed (ui/tests/e2e/conftest.make_seed: slope solved on the first
try, two parabola tasks solved after a wrong answer and a hint, three notes). Time travel uses
Playwright's clock (`page.clock.install`), never real waiting.
"""

from __future__ import annotations

import importlib.util
import json
import sys
from datetime import datetime, timezone
from pathlib import Path

import pytest

HERE = Path(__file__).parent
sys.path.insert(0, str(HERE.parent / "e2e"))
sys.path.insert(0, str(HERE.parent / "core"))

import support  # noqa: E402
from support import THEME_KEY, Guard, goto, seed_script  # noqa: E402

_spec = importlib.util.spec_from_file_location("e2e_conftest", HERE.parent / "e2e" / "conftest.py")
_e2e = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_e2e)

origin = _e2e.origin
playwright_instance = _e2e.playwright_instance
launch = _e2e.launch
make_seed = _e2e.make_seed


def pytest_addoption(parser):
    parser.addoption("--shots", default="out/04ui", help="directory for screenshots")


@pytest.fixture(scope="session")
def shots(request) -> Path:
    p = Path(request.config.getoption("--shots")).resolve() / "learning"
    p.mkdir(parents=True, exist_ok=True)
    return p


@pytest.fixture(scope="session", autouse=True)
def seed(launch, origin):
    support.SEED = make_seed(launch("chromium"), origin)
    yield support.SEED
    support.SEED = None


HOUR = 3600.0
DAY = 24 * HOUR


def app(browser, origin, route=None, *, hours=0.0, viewport=(1440, 900), theme=None, touch=False, seeded=True):
    """New context + page at `route`, `hours` after now (Playwright clock), from the seed.
    Returns (context, page, guard)."""
    ctx = browser.new_context(
        viewport={"width": viewport[0], "height": viewport[1]},
        reduced_motion="reduce",
        has_touch=touch,
        is_mobile=touch and browser.browser_type.name != "firefox",
        # The production CSP stays on, so a violation by the app shows up in the Guard as a
        # console error. axe is evaluated by the driver (support.run_axe), which Chromium and
        # Firefox allow; WebKit refuses the stylesheet axe adds to the page, so only WebKit
        # runs without the policy (review 04ui S7).
        bypass_csp=browser.browser_type.name == "webkit",
    )
    if seeded:
        ctx.add_init_script(seed_script())
    if theme is not None:
        ctx.add_init_script(f"try{{localStorage.setItem({json.dumps(THEME_KEY)},{json.dumps(theme)})}}catch(e){{}}")
    page = ctx.new_page()
    if hours:
        page.clock.install(time=datetime.now(tz=timezone.utc).timestamp() + hours * HOUR)
    guard = Guard(origin)
    guard.attach(page)
    goto(page, origin, route)
    return ctx, page, guard


def store(page) -> dict:
    """The web store as the app keeps it (localStorage `atlas.store`)."""
    return json.loads(page.evaluate("localStorage.getItem('atlas.store')") or "{}")

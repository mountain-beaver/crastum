"""Fixtures for the D2 browser suite. Run from the repository root inside the dev shell:

    pnpm --dir ui run build
    python -m pytest ui/tests/e2e -n 9 --dist load --shots out/D2

Tests carry a per-browser `xdist_group`; `--dist load` ignores it, `--dist loadgroup` keeps one browser per worker.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest
from playwright.sync_api import sync_playwright

sys.path.insert(0, str(Path(__file__).parent))
sys.path.insert(0, str(Path(__file__).parent.parent / "core"))
import support  # noqa: E402
from support import AXE, DIST, SEED_NOTES, serve  # noqa: E402


def pytest_addoption(parser):
    parser.addoption("--shots", default="out/D2", help="directory for screenshots")


@pytest.fixture(scope="session")
def shots(request) -> Path:
    p = Path(request.config.getoption("--shots")).resolve() / "e2e"
    p.mkdir(parents=True, exist_ok=True)
    return p


@pytest.fixture(scope="session")
def origin():
    assert (DIST / "index.html").is_file(), "build the web bundle first: pnpm --dir ui run build"
    assert AXE.is_file(), "axe-core missing: pnpm --dir ui install --frozen-lockfile"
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


# The D2 starting state, now as real learner data (stage 02): the demo used to show slope
# solved, two parabola tasks done with help, and three notes. The same history is entered
# once per worker through the real controls of the web build (graded by the core) and
# copied into each new context's browser store before the app starts (support.SEED).


def make_seed(browser, origin) -> str:
    from answers import enter, open_lesson, pack, right_value, wrong_value

    ctx = browser.new_context(viewport={"width": 1440, "height": 900}, reduced_motion="reduce")
    page = ctx.new_page()
    try:
        open_lesson(page, origin, "slope")
        tasks = pack("slope")["tasks"]
        for i, task in enumerate(tasks):
            enter(page, "slope", task["answer"], right_value(task["answer"]))
            page.locator("[data-testid=feedback-correct]").wait_for()
            if i + 1 < len(tasks):
                page.locator("[data-testid=next-task]").click()
                page.wait_for_function(
                    "id => document.querySelector('[data-testid=question]')?.dataset.task === id", arg=tasks[i + 1]["id"]
                )
        open_lesson(page, origin, "parabola")
        tasks = pack("parabola")["tasks"]
        for i, task in enumerate(tasks[:2]):
            wrong, _ = wrong_value(task)
            enter(page, "parabola", task["answer"], wrong)
            page.locator("[data-testid=feedback-wrong]").wait_for()
            page.locator("[data-testid=hint-button]").click()
            page.locator("[data-testid=hint-level]").first.wait_for()
            enter(page, "parabola", task["answer"], right_value(task["answer"]))
            page.locator("[data-testid=feedback-correct]").wait_for()
            page.locator("[data-testid=next-task]").click()
            page.wait_for_function(
                "id => document.querySelector('[data-testid=question]')?.dataset.task === id", arg=tasks[i + 1]["id"]
            )
        for topic, text in SEED_NOTES.items():
            open_lesson(page, origin, topic)
            page.locator("[data-testid=open-notes]").click()
            page.locator("[data-testid=notes-input]").fill(text)
            page.locator("[data-testid=notes-close]").click()
            page.wait_for_function("() => document.querySelector('[data-testid=open-notes]')?.getAttribute('aria-expanded') === 'false'")
            page.wait_for_function("t => (localStorage.getItem('atlas.store') || '').includes(t)", arg=text[:20])
        # The lesson left on sine, as the D2 sidebar showed it first.
        open_lesson(page, origin, "sine")
        page.wait_for_timeout(600)
        store = json.loads(page.evaluate("localStorage.getItem('atlas.store')"))
        # The explorers start where D2 showed them: the answers are kept, the sliders are not.
        for st in store["states"].values():
            st["scene"] = None
        return json.dumps(store)
    finally:
        ctx.close()


@pytest.fixture(scope="session", autouse=True)
def seed(launch, origin):
    support.SEED = make_seed(launch("chromium"), origin)
    yield support.SEED
    support.SEED = None

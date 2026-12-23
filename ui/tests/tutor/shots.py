"""Screenshots of the web build (Chromium) at 1440 and 393 wide.

    python ui/tests/tutor/shots.py before <web dist> <out dir>
"""

from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).parent
# The tutor folder goes first: its conftest (Host, open_desktop) shadows the e2e one.
sys.path.insert(0, str(HERE.parent / "e2e"))
sys.path.insert(0, str(HERE))
from playwright.sync_api import sync_playwright  # noqa: E402
from support import serve  # noqa: E402

VIEWPORTS = {"1440": (1440, 900), "393": (393, 852)}


def ready(page, url):
    page.goto(url, wait_until="load")
    page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=20000)
    page.wait_for_timeout(600)


def snap(page, out: Path, name: str):
    page.wait_for_timeout(350)
    page.screenshot(path=str(out / f"{name}.png"))


def before(dist: Path, out: Path):
    httpd, origin = serve(dist)
    with sync_playwright() as pw:
        b = pw.chromium.launch()
        for vw, (w, h) in VIEWPORTS.items():
            ctx = b.new_context(viewport={"width": w, "height": h}, reduced_motion="reduce")
            page = ctx.new_page()
            ready(page, f"{origin}/?route=lesson&thread=t-sine")
            page.locator("[data-testid=composer-input]").fill("Why is the sine positive here?")
            page.locator("[data-testid=composer-send]").click()
            page.locator("[data-testid=consent-allow]").wait_for()
            snap(page, out, f"before-consent-{vw}")
            page.locator("[data-testid=consent-allow]").click()
            page.locator("[data-testid=tutor-message]").last.wait_for(timeout=10000)
            page.wait_for_timeout(1500)
            snap(page, out, f"before-tutor-{vw}")
            ready(page, f"{origin}/?route=settings/models")
            snap(page, out, f"before-models-{vw}")
            ready(page, f"{origin}/?route=skills")
            snap(page, out, f"before-skills-{vw}")
            ready(page, f"{origin}/?route=start")
            page.get_by_role("textbox").first.fill("Bayesian inference")
            snap(page, out, f"before-start-{vw}")
            ctx.close()
        b.close()
    httpd.shutdown()


if __name__ == "__main__":
    before(Path(sys.argv[2]).resolve(), Path(sys.argv[3]).resolve())

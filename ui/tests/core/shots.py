"""Before/after screenshots of stage 02 (Chromium): lesson, practice, exam and Settings > Data
at 1440 and 393 wide. Run against a built dist:

    python ui/tests/core/shots.py <dist dir> <out dir> [before|after]

`before` drives the D2 build (demo data), `after` the stage 02 build (real core); the same
clicks, so differences come from data. `after` also shows a wrong answer with its repair.
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent / "e2e"))
from playwright.sync_api import sync_playwright  # noqa: E402
from support import serve  # noqa: E402

VIEWPORTS = {"1440": (1440, 900), "393": (393, 852)}


def ready(page, url):
    page.goto(url, wait_until="load")
    page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=15000)
    page.wait_for_timeout(600)


def main(dist: Path, out: Path, phase: str):
    out.mkdir(parents=True, exist_ok=True)
    httpd, origin = serve(dist)
    with sync_playwright() as pw:
        b = pw.chromium.launch()
        for name, (w, h) in VIEWPORTS.items():
            ctx = b.new_context(viewport={"width": w, "height": h}, reduced_motion="reduce")
            page = ctx.new_page()
            ready(page, f"{origin}/?route=lesson&thread=t-sine")
            page.wait_for_selector("[data-testid=scene-canvas]:is([data-draws], svg)")
            page.wait_for_timeout(400)
            page.screenshot(path=str(out / f"{phase}-lesson-{name}.png"))
            if phase == "after":
                slider = page.locator("[data-testid=scene-slider]")
                slider.focus()
                page.keyboard.press("End")
                page.locator("[data-testid=check]").click()
                page.locator("[data-testid=feedback-wrong]").wait_for()
                page.locator("[data-testid=feedback]").scroll_into_view_if_needed()
                page.wait_for_timeout(300)
                page.screenshot(path=str(out / f"{phase}-lesson-repair-{name}.png"))
            ready(page, f"{origin}/?route=practice/training")
            page.screenshot(path=str(out / f"{phase}-practice-{name}.png"))
            page.get_by_role("button", name="Exam", exact=False).first.click()
            page.wait_for_timeout(600)
            page.screenshot(path=str(out / f"{phase}-exam-{name}.png"))
            ready(page, f"{origin}/?route=settings/data")
            page.screenshot(path=str(out / f"{phase}-settings-data-{name}.png"))
            ctx.close()
        b.close()
    httpd.shutdown()


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), sys.argv[3] if len(sys.argv) > 3 else "after")

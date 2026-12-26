"""Before and after screenshots of stage 04ui at 1440 and 393 wide (Chromium, web build).

    pnpm --dir ui run build
    python ui/tests/learning/shots.py before|after out/04ui/screens

The starting state is the browser suite's seed (real answers entered through the controls,
ui/tests/e2e/conftest.make_seed). Every view is opened through the route it has in the app;
`before` was taken on the stage 05ui build (main), so views that did not exist yet show the
screen they now live on.
"""

from __future__ import annotations

import sys
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).parent
sys.path.insert(0, str(HERE.parent / "core"))
sys.path.insert(0, str(HERE.parent / "e2e"))

from conftest import make_seed  # noqa: E402
from playwright.sync_api import sync_playwright  # noqa: E402
from support import DIST, seed_script, serve  # noqa: E402

SIZES = {"1440": (1440, 900), "393": (393, 873)}

# name -> route (both phases); `after` adds a step per view where the view needs a control.
VIEWS = {
    "review": "practice/review",
    "evidence": "lesson&thread=t-sine",
    "map": "plan/map",
    "calibration": "plan/confidence",
    "route": "plan/route",
    "mixed": "practice/training",
    "lab": "lab/solids",
}
BEFORE_ROUTES = {"review": "practice/training", "map": "plan/curriculum"}


def snap(page, out: Path, name: str):
    page.wait_for_timeout(500)
    page.screenshot(path=str(out / f"{name}.png"), full_page=False)
    print("shot", out / f"{name}.png")


def after_step(page, view: str):
    """Brings the view into the state the screenshot shows (after phase only)."""
    if view == "evidence":
        page.locator("[data-testid=evidence-confidence] [role=radio]").nth(3).click()
        page.locator("[data-testid=evidence-toggle]").click()
        page.locator("[data-testid=evidence-reasoning]").fill("The point is at the top of the circle, so the height is 1.")
        page.locator("[data-testid=evidence]").scroll_into_view_if_needed()
    elif view == "review":
        page.locator("[data-testid=review-item]").first.wait_for(timeout=15000)
    elif view == "route":
        page.locator("[data-testid=route-stop]").first.wait_for(timeout=15000)
    elif view == "map":
        page.locator("[data-testid=map-node] [data-category]").first.wait_for(timeout=15000)
    elif view == "calibration":
        page.locator("[data-testid=calibration-table]").scroll_into_view_if_needed()
    elif view == "lab":
        page.get_by_role("heading", name="Test your prediction").scroll_into_view_if_needed()


def with_confidence(b, origin, seed: str) -> str:
    """The seed plus three Ohm's law answers with a confidence (sure and right, sure but
    wrong, unsure but right), entered through the lesson's controls, so Confidence has a
    calibration summary to show."""
    from answers import enter, open_lesson, pack, right_value, wrong_value

    ctx = b.new_context(viewport={"width": 1440, "height": 900}, reduced_motion="reduce")
    ctx.add_init_script(seed_script(seed))
    page = ctx.new_page()
    tasks = pack("ohm")["tasks"]

    def confidence(n):
        page.locator("[data-testid=evidence-confidence] [role=radio]").nth(n - 1).click()

    open_lesson(page, origin, "ohm")
    page.locator("[data-testid=question][data-task]").wait_for()
    confidence(5)
    enter(page, "ohm", tasks[0]["answer"], right_value(tasks[0]["answer"]))
    page.locator("[data-testid=feedback-correct]").wait_for()
    page.locator("[data-testid=next-task]").click()
    page.wait_for_function("() => document.querySelector('[data-testid=question]')?.dataset.task === 'current'")
    confidence(4)
    enter(page, "ohm", tasks[1]["answer"], wrong_value(tasks[1])[0])
    page.locator("[data-testid=feedback-wrong]").wait_for()
    confidence(2)
    enter(page, "ohm", tasks[1]["answer"], right_value(tasks[1]["answer"]))
    page.locator("[data-testid=feedback-correct]").wait_for()
    out = page.evaluate("localStorage.getItem('atlas.store')")
    ctx.close()
    return out


def main():
    phase, out = sys.argv[1], Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    httpd, origin = serve(DIST)
    with sync_playwright() as pw:
        b = pw.chromium.launch()
        seed = make_seed(b, origin)
        if phase == "after":
            seed = with_confidence(b, origin, seed)
        for vw, size in SIZES.items():
            for view, route in VIEWS.items():
                if phase == "before":
                    route = BEFORE_ROUTES.get(view, route)
                ctx = b.new_context(viewport={"width": size[0], "height": size[1]}, reduced_motion="reduce")
                ctx.add_init_script(seed_script(seed))
                page = ctx.new_page()
                if phase == "after" and view == "review":
                    # Two days later: the seeded answers are due.
                    page.clock.install(time=datetime.now(tz=timezone.utc).timestamp() + 2.5 * 86400)
                page.goto(f"{origin}/?route={route}")
                page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=15000)
                if phase == "after":
                    after_step(page, view)
                snap(page, out, f"{phase}-{view}-{vw}")
                ctx.close()
        b.close()
    httpd.shutdown()


if __name__ == "__main__":
    main()

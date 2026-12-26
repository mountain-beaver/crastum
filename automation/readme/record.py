"""Real frames of the program for the README: the wheel, the check, the review a day later, the
built-in models. The replies and tasks are samples of the fixture model. Run by build.sh."""

import json
import os

from conftest import *  # noqa: F401,F403
from mvp2_support import T, connect_model, goto, open_desktop, restart, settle, wait_done
from support import open_options
from shots_readme import QUESTION, REPLY, TASKS, look
from test_check_to_review import answer, check, open_review
from test_sine import CARD, open_sine_from_sidebar

THEME = os.environ.get("HERO_THEME", "dark")
DAY_S = 86_400
NARROW = {"width": 610, "height": 1000}
WIDE = {"width": 1440, "height": 900}
SET = """([s,v]) => { const e = document.querySelector(s); const d = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value');
 d.set.call(e, v); e.dispatchEvent(new Event('input',{bubbles:true})); e.dispatchEvent(new Event('change',{bubbles:true})); }"""


class Sharp:
    """The browser of the suite, drawing three device pixels per CSS pixel."""
    def __init__(self, browser): self.b = browser
    def new_context(self, **kw): return self.b.new_context(device_scale_factor=3, **kw)


def card(page, sel, path):
    page.set_viewport_size(NARROW); page.wait_for_timeout(500)
    # The floating "to the end" button of the conversation would lie on the card.
    page.evaluate("""s => { const c = document.querySelector(s); for (const b of document.querySelectorAll('button'))
      if (!c.contains(b) && ['absolute','fixed','sticky'].includes(getComputedStyle(b).position)) b.style.opacity = 0; }""", sel)
    page.locator(sel).first.screenshot(path=path)
    page.set_viewport_size(WIDE); page.wait_for_timeout(300)


def test_wheel(launch, host, run_dir):
    ctx, page, _ = open_desktop(Sharp(launch("chromium")), host)
    look(page, THEME); open_sine_from_sidebar(page)
    page.set_viewport_size({"width": 640, "height": 1000}); page.wait_for_timeout(1000)
    sel = f"{CARD} [data-testid=scene-slider]"
    for a in range(0, 361, 2):
        page.evaluate(SET, [sel, str(a)]); page.wait_for_timeout(20)
        page.locator(CARD).screenshot(path=run_dir / f"wheel-{a:03d}.png")
    ctx.close()


def test_cards(launch, host, host_factory, open_model, run_dir):
    ctx, page, _ = open_desktop(Sharp(launch("chromium")), host)
    connect_model(page, open_model, label="My model"); look(page, THEME); open_sine_from_sidebar(page)
    open_model.script({"text": REPLY, "chunks": 5})
    page.locator("[data-testid=composer-input]").fill(QUESTION); page.keyboard.press("Enter")
    done = wait_done(page); done.locator(CARD).wait_for(timeout=T); settle(page)
    open_model.script({"text": json.dumps(TASKS), "chunks": 4})
    page.locator("[data-testid=message-check]").last.click()
    page.locator("[data-testid=micro-check][data-phase=open]").wait_for(timeout=T); page.wait_for_timeout(600)
    mc = "[data-testid=micro-check]"
    card(page, mc, run_dir / "check-0.png")
    open_options(check(page)); check(page).locator("[data-testid=choice][data-key=a]").click(); card(page, mc, run_dir / "check-1.png")
    answer(page, "correct"); page.wait_for_timeout(500); card(page, mc, run_dir / "check-2.png")
    page.locator("[data-testid=check-next]").click()
    check(page).locator("input").first.fill("0.5"); answer(page, "correct"); page.locator("[data-testid=check-next]").click()
    page.locator("[data-testid=check-summary]").wait_for(timeout=T); settle(page)
    h = restart(ctx, host, lambda: host_factory(days_later=1))
    ctx, page, _ = open_desktop(Sharp(launch("chromium")), h, route="start")
    page.clock.set_system_time(page.evaluate("Date.now()") / 1000 + DAY_S)
    open_review(page); item = page.locator("[data-testid=review-item]"); item.wait_for(timeout=T); page.wait_for_timeout(600)
    ri = "[data-testid=review-item]"
    card(page, ri, run_dir / "review-0.png")
    open_options(item); page.locator(f"{ri} [data-testid=choice][data-key=a]").click(); card(page, ri, run_dir / "review-1.png")
    ctx.close()


def test_topics(launch, host, run_dir):
    ctx, page, _ = open_desktop(Sharp(launch("chromium")), host); look(page, THEME); goto(page, "start")
    page.locator("[data-testid=builtin-topic][data-topic=harmonic] [data-testid=builtin-open]").click(); page.wait_for_timeout(700)
    page.set_viewport_size({"width": 480, "height": 900}); page.wait_for_timeout(900)
    page.screenshot(path=run_dir / "topic-harmonic.png")
    page.set_viewport_size({"width": 480, "height": 900}); goto(page, "lab/solids"); page.wait_for_timeout(1500)
    page.screenshot(path=run_dir / "topic-solids.png"); ctx.close()


def test_proof(launch, host, open_model, run_dir):
    """40 and 140 degrees on one picture: the wheel as the app draws it for a reply that compares two angles."""
    ctx, page, _ = open_desktop(Sharp(launch("chromium")), host)
    connect_model(page, open_model, label="My model"); look(page, THEME); open_sine_from_sidebar(page)
    scene = {"kind": "scene_update", "params": [140], "lens": "compare", "start": 40, "target": 140, "marks": [40, 140]}
    open_model.script({"text": f"Same height.\n\n```atlas-visual\n{json.dumps(scene)}\n```\n\nSame sine.", "chunks": 3})
    page.locator("[data-testid=composer-input]").fill("Why do 40° and 140° have the same sine?"); page.keyboard.press("Enter")
    done = wait_done(page); done.locator(CARD).wait_for(timeout=T); settle(page)
    page.set_viewport_size({"width": 640, "height": 1000}); page.wait_for_timeout(1200)
    page.locator(CARD).screenshot(path=run_dir / "circle.png")
    ctx.close()

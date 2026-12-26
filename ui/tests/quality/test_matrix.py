"""Behavioural assertions of reference/TESTING.md through the public UI, at the seven viewports
of the plan (320x640, 360x800, 393x873, 640x360, 768x1024, 1280x720, 1440x900) in Chromium,
Firefox and WebKit, on the release web bundle (the core in WASM, data in the browser store).

Every test uses real controls only (keys, clicks, fields); the answer keys come from packs/*.json
for what to type and the screen is read for what happened:

- changed test evidence: a wrong answer, then a right one; the first try stays recorded;
- wrong context: attach 55 degrees, move to 56, the committed attachment still reads 55;
- lost work: a note and a draft survive a reload;
- unsafe or routing flows: the plan, practice and lab screens open from the navigation and fit.
"""

from __future__ import annotations

import json

import pytest
from answers import enter, open_lesson, pack, right_value, wrong_value
from conftest import open_page
from playwright.sync_api import expect
from support import BROWSERS, VIEWPORTS, DRAWER_MAX, active, horizontal_overflow, run_axe, wait_settled

COMBOS = [
    pytest.param(b, v, id=f"{b}-{v[0]}x{v[1]}", marks=pytest.mark.xdist_group(b)) for b in BROWSERS for v in VIEWPORTS
]


def page_for(launch, origin, browser_name, viewport, path=""):
    touch = viewport[0] < 800
    return open_page(launch(browser_name), origin, path, viewport=viewport, touch=touch, reduced_motion="reduce")


def store(page) -> dict:
    return json.loads(page.evaluate("localStorage.getItem('atlas.store')") or "{}")


def receipts(page, task_id: str) -> list[dict]:
    return [
        m["attachment"]
        for m in store(page).get("messages", [])
        if m.get("attachment") and task_id in str(m["attachment"].get("session_id", ""))
    ]


def go(page, name: str):
    """Opens a primary area from the navigation: the sidebar, or its drawer on narrow screens."""
    close = page.get_by_test_id("settings-close")
    if close.is_visible():  # an area is opened from the app, not from inside Settings
        close.click()
        wait_settled(page, 350)
    nav = page.locator("[data-testid=sidebar]")
    if nav.get_attribute("data-state") == "closed":
        page.locator("[data-testid=header] [data-sidebar-toggle]").click()
        wait_settled(page, 350)
    if name == "Models":
        # The model switcher of the sidebar says where models are set up; in the web build that
        # is the desktop app, and the section of Settings is where the learner reads about them.
        nav.get_by_test_id("model-switcher").click()
        menu = page.get_by_role("dialog", name="Choose the model that answers")
        expect(menu).to_contain_text("Models work in the desktop app.")
        page.keyboard.press("Escape")
        expect(menu).to_be_hidden()
        nav.get_by_test_id("nav-settings").click()
        wait_settled(page, 350)
        assert active(page)["tag"] == "dialog", f"focus after opening Settings: {active(page)}"
        page.locator("[data-testid=settings-home-models]:visible, [data-testid=settings-nav-models]:visible").first.click()
    else:
        # The badge of due cards belongs to the name of Review, so that one is found by its test ID.
        ids = {"Review": "nav-practice", "Settings": "nav-settings"}
        item = nav.get_by_test_id(ids[name]) if name in ids else nav.get_by_role("button", name=name, exact=True)
        item.click()
    wait_settled(page, 350)


@pytest.mark.parametrize("browser_name,viewport", COMBOS)
def test_wrong_then_right_keeps_the_first_try(launch, origin, browser_name, viewport):
    ctx, page, guard = page_for(launch, origin, browser_name, viewport, "?route=lesson&thread=t-sine")
    try:
        open_lesson(page, origin, "sine")
        assert horizontal_overflow(page) == []
        # The task on screen (the first of the lesson), whatever its answer kind.
        shown = page.locator("[data-testid=question]").get_attribute("data-task")
        task = next(t for t in pack("sine")["tasks"] if t["id"] == shown)
        wrong, repair = wrong_value(task)
        enter(page, "sine", task["answer"], wrong)
        expect(page.locator("[data-testid=feedback-wrong]")).to_be_visible()
        expect(page.locator("[data-testid=feedback-wrong]")).to_have_text(f"Not correct. {repair}")
        assert horizontal_overflow(page) == []
        enter(page, "sine", task["answer"], right_value(task["answer"]))
        expect(page.locator("[data-testid=feedback-correct]")).to_be_visible()
        got = receipts(page, task["id"])
        assert [r.get("correct") for r in got] == [False, True], got
        # Ask later: a reload does not turn the first try into a success.
        page.reload()
        page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=15000)
        later = receipts(page, task["id"])
        assert [r.get("correct") for r in later] == [False, True], later
        assert horizontal_overflow(page) == []
        guard.check(f"{browser_name} {viewport}")
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name,viewport", COMBOS)
def test_attached_values_stay_at_55_when_the_slider_moves_to_56(launch, origin, browser_name, viewport):
    ctx, page, guard = page_for(launch, origin, browser_name, viewport, "?route=lesson&thread=t-sine")
    try:
        open_lesson(page, origin, "sine")
        slider = page.locator("[data-testid=scene-slider]")
        slider.wait_for()
        assert slider.input_value() == "55"
        page.locator("[data-testid=scene-attach]").click()
        att = page.locator("[data-testid=composer-attachment]")
        expect(att).to_have_count(1)
        # Wait for the row around it to open before reading it: WebKit reports an empty innerText
        # while the row still clips it to zero height.
        page.wait_for_function(
            "() => { const e = document.querySelector('[data-testid=composer-attachment]');"
            " return !!e && e.parentElement.getBoundingClientRect().height >= e.getBoundingClientRect().height }"
        )
        committed = att.inner_text().strip()
        assert "55" in committed, committed
        slider.focus()
        page.keyboard.press("ArrowRight")
        assert slider.input_value() == "56"
        assert att.inner_text().strip() == committed, "the committed attachment followed the slider"
        assert "56" not in att.inner_text()
        guard.check(f"{browser_name} {viewport}")
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name,viewport", COMBOS)
def test_a_note_survives_a_reload(launch, origin, browser_name, viewport):
    ctx, page, guard = page_for(launch, origin, browser_name, viewport, "?route=lesson&thread=t-ohm")
    try:
        open_lesson(page, origin, "ohm")
        page.locator("[data-testid=open-notes]").click()
        notes = page.locator("[data-testid=notes-input]")
        text = f"V = I R at {viewport[0]}x{viewport[1]} in {browser_name}"
        notes.fill(text)
        page.locator("[data-testid=notes-close]").click()
        page.locator("dialog[open]").wait_for(state="detached")
        page.reload()
        page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=15000)
        open_lesson(page, origin, "ohm")
        page.locator("[data-testid=open-notes]").click()
        assert page.locator("[data-testid=notes-input]").input_value() == text
        page.keyboard.press("Escape")
        guard.check(f"{browser_name} {viewport}")
    finally:
        ctx.close()


# The plan is headed by its goal (D-119).
AREAS = [("Plan", "Math for robotics"), ("Review", "Review"), ("Settings", "Settings"), ("Models", "AI & Tutor")]


@pytest.mark.parametrize("browser_name,viewport", COMBOS)
def test_every_area_opens_from_the_navigation_and_fits(launch, origin, browser_name, viewport):
    ctx, page, guard = page_for(launch, origin, browser_name, viewport)
    try:
        for name, heading in AREAS:
            if name == "Settings" and viewport[0] > DRAWER_MAX:
                heading = "AI & Tutor"  # a narrow window opens on the list, a wide one on the first section
            go(page, name)
            expect(page.locator("h1[data-page-heading]:not([inert] *)")).to_have_text(heading)
            assert horizontal_overflow(page) == [], f"{name} at {viewport}"
            if name == "Models" and viewport[0] > DRAWER_MAX:
                # The rail of a wide window keeps the focus on the section chosen in it.
                assert active(page)["testid"] == "settings-nav-models", active(page)
            elif name == "Settings":
                # A window of its own takes the focus as a whole and says its name (D-129).
                assert active(page)["tag"] == "dialog" and active(page)["label"] == "Settings", active(page)
            else:
                assert active(page)["heading"], f"focus after opening {name}: {active(page)}"
        # The drawer is a drawer below 960 px and a sidebar above it.
        state = page.locator("[data-testid=sidebar]").get_attribute("data-state")
        assert (state == "closed") == (viewport[0] <= DRAWER_MAX), (viewport, state)
        guard.check(f"{browser_name} {viewport}")
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name,viewport", COMBOS)
def test_lab_prediction_is_graded_and_the_screen_has_no_axe_violation(launch, origin, browser_name, viewport):
    ctx, page, guard = page_for(launch, origin, browser_name, viewport, "?route=lab/solids")
    try:
        feedback = page.get_by_test_id("prediction-feedback")
        page.get_by_role("button", name="It halves").click()
        expect(feedback).to_contain_text("Not quite.")
        page.get_by_role("button", name="It falls to one third").click()
        expect(feedback).to_contain_text("Correct.")
        assert horizontal_overflow(page) == []
        assert run_axe(page) == []
        guard.check(f"{browser_name} {viewport}")
    finally:
        ctx.close()

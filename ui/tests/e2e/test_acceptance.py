"""Defects of the second acceptance run of the core, in the browser."""

import json
from datetime import date, timedelta

import pytest

import support
from support import goto, open_app

pytestmark = pytest.mark.xdist_group("chromium")

RU = "Object.defineProperty(navigator,'languages',{get:()=>['ru-RU']});Object.defineProperty(navigator,'language',{get:()=>'ru-RU'})"
STORE = "localStorage.getItem('atlas.store')"


def days_ago(n):
    return f"{{const D=Date,s={n}*86400000;Date=class extends D{{constructor(...a){{super(...(a.length?a:[D.now()-s]))}}static now(){{return D.now()-s}}}}}}"


def keep(store):
    """Init script: this store, unless the page already has one."""
    return f"if(localStorage.getItem('atlas.store')===null)localStorage.setItem('atlas.store',{json.dumps(store)})"


def opened(browser, origin, route, *, store=None, scripts=(), viewport=(1440, 900)):
    init = ";".join([*([keep(store)] if store else []), *scripts]) or None
    return open_app(browser, origin, route=route, viewport=viewport, seeded=False, init_script=init)


def focused(page):
    return page.evaluate("document.activeElement.dataset.testid || document.activeElement.tagName")


def question(page):
    page.wait_for_selector("[data-testid=question][data-task]", timeout=15000)


def test_enter_in_set_angle_sets_the_angle_and_grades_nothing(launch, origin):
    ctx, page, guard = opened(launch("chromium"), origin, "lesson&thread=t-sine")
    try:
        question(page)
        number = page.get_by_label("Set angle")
        number.fill("90")
        number.press("Enter")
        page.wait_for_timeout(700)
        assert page.locator("[data-testid=verdict]").get_attribute("data-state") == "none"
        assert page.locator("[data-testid=scene-slider]").input_value() == "90"
        number.fill("")
        number.press("Enter")
        assert number.input_value() == "90", "an empty field keeps the angle"
        page.locator("[data-testid=check]").click()
        page.locator("[data-testid=feedback-correct]").wait_for()
        guard.check()
    finally:
        ctx.close()


def test_enter_in_the_answer_field_keeps_the_focus(launch, origin):
    ctx, page, guard = opened(launch("chromium"), origin, "lesson&thread=t-slope")
    try:
        question(page)
        field = page.locator("[data-testid=answer-input]")
        field.fill("5")
        field.evaluate("e => new MutationObserver(() => { if (e.disabled) window.__off = true }).observe(e, {attributes: true})")
        field.press("Enter")
        page.locator("[data-testid=feedback-wrong]").wait_for()
        assert not page.evaluate("window.__off === true"), "a disabled field loses the focus"
        assert focused(page) == "answer-input"
        field.fill("2")
        field.press("Enter")
        page.locator("[data-testid=feedback-correct]").wait_for()
        page.wait_for_function("() => document.activeElement.dataset.testid === 'check'", timeout=3000)
        guard.check()
    finally:
        ctx.close()


def test_a_review_model_speaks_russian(launch, origin):
    browser = launch("chromium")
    ctx, page, guard = opened(browser, origin, "lesson&thread=t-sine", scripts=[days_ago(10)])
    question(page)
    page.locator("[data-testid=scene-slider]").fill("90")
    page.locator("[data-testid=check]").click()
    page.locator("[data-testid=feedback-correct]").wait_for()
    page.wait_for_timeout(500)
    store = page.evaluate(STORE)
    ctx.close()

    ctx, page, guard = opened(browser, origin, "practice/review", store=store, scripts=[RU])
    try:
        page.get_by_role("button", name="Начать").click()
        scene = page.locator("[data-testid=review-item] [data-testid=scene]")
        scene.wait_for()
        assert scene.locator("h2").inner_text().strip() == "Единичная окружность"
        assert scene.locator("[data-testid=scene-slider]").get_attribute("aria-label") == "Угол в градусах"
        guard.check()
    finally:
        ctx.close()


def answered_on_two_days(browser, origin):
    """One skill of the slope lesson that holds: right ten days ago and right yesterday."""
    ctx, page, _ = opened(browser, origin, "lesson&thread=t-slope", scripts=[days_ago(10)])
    question(page)
    page.locator("[data-testid=answer-input]").fill("2")
    page.locator("[data-testid=check]").click()
    page.locator("[data-testid=feedback-correct]").wait_for()
    page.wait_for_timeout(500)
    store = page.evaluate(STORE)
    ctx.close()
    ctx, page, _ = opened(browser, origin, "practice/review", store=store, scripts=[days_ago(1)])
    page.get_by_role("button", name="Start").click()
    page.locator("[data-testid=answer-input]").fill("4")  # The next variant: (1, 3) and (3, 11).
    page.locator("[data-testid=answer-input]").press("Enter")
    page.locator("[data-testid=review-verdict][data-correct=true]").wait_for()
    page.wait_for_timeout(500)
    store = json.loads(page.evaluate(STORE))
    ctx.close()
    return store


def test_a_folder_where_everything_holds(launch, origin):
    browser = launch("chromium")
    store = answered_on_two_days(browser, origin)
    store["folders"] = [{"id": "f-1", "name": "Trigonometry and slopes test", "subject": "mathematics",
                         "test_date": "2099-02-12", "created_utc": 1}]
    for thread in store["threads"]:
        if thread["id"] == "t-slope":
            thread.update(folder_id="f-1", subject="mathematics")
    for size, crumb in (((1440, 900), False), ((393, 852), True)):
        ctx, page, guard = opened(browser, origin, "folder/f-1", store=json.dumps(store), viewport=size)
        try:
            card = page.locator("[data-testid=exam-card]")
            card.wait_for()
            assert page.locator("[data-testid=place-page] header p").inner_text().endswith("1 holding")
            assert "come back" not in card.inner_text()
            colours = page.locator("[data-testid=place-prepare]").evaluate(
                "e => [getComputedStyle(e).backgroundColor, getComputedStyle(e.closest('.exam').querySelector('.count')).color]")
            assert colours[0] == colours[1], f"Prepare takes the colour of the subject: {colours}"
            assert page.locator("[data-testid=place-page] > .crumb").is_visible() is crumb
            guard.check()
        finally:
            ctx.close()


def test_a_verdict_names_the_day_before_the_folder_test(launch, origin):
    """The schedule alone would bring the task back after the test; the learner sees the earlier day."""
    browser = launch("chromium")
    ctx, page, _ = opened(browser, origin, "lesson&thread=t-slope", scripts=[days_ago(10)])
    question(page)
    page.locator("[data-testid=answer-input]").fill("2")
    page.locator("[data-testid=check]").click()
    page.locator("[data-testid=feedback-correct]").wait_for()
    page.wait_for_timeout(500)
    store = json.loads(page.evaluate(STORE))
    ctx.close()
    test = date.today() + timedelta(days=3)
    store["folders"] = [{"id": "f-1", "name": "Test", "subject": "mathematics", "test_date": test.isoformat(), "created_utc": 1}]
    for thread in store["threads"]:
        if thread["id"] == "t-slope":
            thread.update(folder_id="f-1", subject="mathematics")
    ctx, page, guard = opened(browser, origin, "practice/review", store=json.dumps(store))
    try:
        page.get_by_role("button", name="Start").click()
        page.locator("[data-testid=answer-input]").fill("4")
        page.locator("[data-testid=answer-input]").press("Enter")
        verdict = page.locator("[data-testid=review-verdict][data-correct=true]")
        verdict.wait_for()
        text = verdict.inner_text()
        assert "tomorrow" in text or "in 2 days" in text, text
        guard.check()
    finally:
        ctx.close()


def test_the_lab_strip_shows_that_it_scrolls(launch, origin):
    ctx, page, guard = opened(launch("chromium"), origin, "lab/sine", viewport=(393, 852))
    try:
        page.locator("[data-testid=strip-more-end]").wait_for()
        assert page.locator("[role=tablist]").evaluate("e => getComputedStyle(e).maskImage") != "none"
        guard.check()
    finally:
        ctx.close()

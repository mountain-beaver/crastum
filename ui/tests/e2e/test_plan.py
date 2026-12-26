"""Plan & Map. The goal page (D-118, D-119): the route with the next step, the map of the goal,
the sheet of a step, goals of the learner's own with a folder and a test date. Behind it the
weekly plan: the strip with the goal and the next step, the map of topics with its sheet, the
route by weeks, the confidence view, the edit / preview / placement sheet (D-53), Apply and Undo
with a toast, axe on every state."""

from __future__ import annotations

import re
from datetime import datetime, timezone

import pytest

from answers import enter, finish_exam, open_lesson, pack, wrong_value
from support import (
    unfold_builtin,
    goto,
    BROWSERS,
    VIEWPORTS,
    active,
    current_route,
    horizontal_overflow,
    open_app,
    open_weekly,
    run_axe,
    shot,
    wait_settled,
)


def params(*browsers, viewports=None):
    out = []
    for b in browsers:
        for vp in viewports or [None]:
            args = (b, vp) if viewports else (b,)
            name = f"{b}-{vp[0]}x{vp[1]}" if viewports else b
            out.append(pytest.param(*args, id=name, marks=pytest.mark.xdist_group(b)))
    return out


def fmt(violations):
    return "\n".join(f"{v['id']} ({v['impact']}): {v['help']}\n    " + "\n    ".join(v["nodes"]) for v in violations)


def plan(launch, origin, browser, route="plan/route", viewport=(1440, 900), **kw):
    """The weekly plan on the view of `route` (the learner comes to it from the goal page)."""
    area, _, view = route.partition("/")
    first = "plan/route" if area == "plan" else route
    ctx, page, guard = open_app(launch(browser), origin, viewport=viewport, route=first, **kw)
    if area == "plan":
        open_weekly(page, view)
    return ctx, page, guard


def row(page, name):
    # In the plan only: the sidebar lists the same topics (with no time before first use).
    return page.locator("#main").get_by_role("button", name=name, exact=True)


def switch(page, name):
    page.get_by_role("radiogroup", name="Plan view").get_by_role("radio", name=name).click()


def stop(page, topic):
    return page.locator(f"[data-testid=route-stop][data-topic={topic}]")


def node(page, topic):
    return page.locator(f"[data-testid=map-node][data-id={topic}]")


def open_topic(page, topic):
    """The sheet of a topic, from its node on the map."""
    node(page, topic).click()
    page.locator("[data-testid=topic-sheet] [data-testid=task-node]").first.wait_for()
    wait_settled(page)
    return page.locator("dialog[open]")


def on_route(page, route):
    page.wait_for_function("r => document.querySelector('[data-testid=shell]').dataset.route === r", arg=route)


ROBOTICS = ["Slope of a line", "Shifting a parabola", "Sine and the unit circle", "Harmonic motion"]
# A placement that passed parabola moves it to the end; the rest keep their order.
AFTER_PLACEMENT = ["Slope of a line", "Sine and the unit circle", "Harmonic motion", "Shifting a parabola"]


def topic_order(page):
    """Topic titles of the route's weeks, in order."""
    titles = page.locator("[data-testid=route-week] [data-testid=route-stop] h3").all_inner_texts()
    return [t.strip() for t in titles if t.strip() in ROBOTICS]


def open_edit(page):
    page.get_by_role("button", name="Edit plan").click()
    page.get_by_role("dialog", name="Edit plan").wait_for(state="visible")
    wait_settled(page)
    # The sheet's name follows its step, so keep hold of it by being open.
    return page.locator("dialog[open]")


def choose_goal(sheet, goal):
    """A built-in goal is offered as a suggestion under the field."""
    sheet.get_by_role("button", name=goal, exact=True).click()


def type_goal(sheet, text):
    sheet.get_by_label("What is your goal?").fill(text)


def set_days(sheet, days):
    """The stepper shows '<n> days'; press More / Fewer until it reads `days`."""
    shown = lambda: int(sheet.get_by_test_id("plan-days").inner_text().split()[0])  # noqa: E731
    while shown() != days:
        sheet.get_by_role("button", name="More days" if shown() < days else "Fewer days").click()


def schedule(page) -> str:
    """The goal and the pace of the strip; the pace is kept together with no-break spaces."""
    goal = page.get_by_test_id("plan-goal").inner_text()
    pace = page.locator("[data-testid=plan-pace] span").first.inner_text()
    return " ".join(f"{goal} · {pace}".split())


# ------------------------------------------------------------------ the goal page (D-118, D-119)


def goal_states(page, testid: str, key: str) -> list[tuple[str, str]]:
    return [(e.get_attribute(key), e.get_attribute("data-state")) for e in page.get_by_test_id(testid).all()]


def progress(page) -> str:
    return " ".join(page.get_by_test_id("plan-strip").locator(".progress p").inner_text().split())


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_goal_route_says_what_is_next(launch, origin, shots, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="plan/route")
    try:
        assert page.locator("h1").inner_text() == "Math for robotics"
        # The seed solved all of slope and two parabola tasks today: nothing holds yet (D-118, right
        # answers on two days). Slope has passed for now, so the plan goes on with what builds on it.
        stops = goal_states(page, "route-stop", "data-topic")
        assert stops == [("slope", "learning"), ("parabola", "next"), ("sine", "learning"), ("harmonic", "planned")], stops
        # The state is words too.
        words = page.get_by_test_id("route-state").all_inner_texts()
        assert words == ["Learning", "Next", "Learning", "Planned"], words
        assert progress(page) == "Remembered 0 of 4"
        hero = page.get_by_test_id("next-step")
        assert hero.locator("h2").inner_text() == "Shifting a parabola"
        assert hero.locator(".reason").inner_text().strip(), "the next step says why"
        shot(page, shots / f"plan/{browser_name}-goal-route.png", guard)
        page.get_by_label("All topics").select_option("learning")
        assert goal_states(page, "route-stop", "data-topic") == [("slope", "learning"), ("sine", "learning")]
        page.get_by_label("All topics").select_option("review")
        assert page.get_by_test_id("route-stop").count() == 0
        assert "No topics match this filter" in page.get_by_test_id("route").inner_text()
        hero.get_by_role("button", name="Continue").click()
        on_route(page, "lesson")
        assert page.locator("h1").inner_text() == "Shifting a parabola"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_the_plan_says_when_to_come_back(launch, origin, shots, browser_name):
    """Slope was solved today and the rest is known: nothing is next, and slope is not remembered yet."""
    known = "try{localStorage.setItem('atlas.demo.planKnown', JSON.stringify(['parabola','sine','harmonic']))}catch(e){}"
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="plan/route", init_script=known)
    try:
        assert goal_states(page, "route-stop", "data-topic") == [
            ("slope", "learning"), ("parabola", "settled"), ("sine", "settled"), ("harmonic", "settled")]
        assert progress(page) == "Remembered 3 of 4"
        hero = page.get_by_test_id("next-step")
        assert re.fullmatch(r"Nothing due · next (tomorrow|in) .+", hero.locator("h2").inner_text()), hero.inner_text()
        assert hero.get_by_role("button", name="Continue").count() == 0
        shot(page, shots / f"plan/{browser_name}-goal-waiting.png", guard)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_goal_map_step_sheet_and_i_know_this(launch, origin, shots, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="plan/map")
    try:
        before = goal_states(page, "map-node", "data-id")
        assert sorted(before) == [("harmonic", "planned"), ("parabola", "next"), ("sine", "learning"), ("slope", "learning")], before
        edges = {(e.get_attribute("data-from"), e.get_attribute("data-to")) for e in page.get_by_test_id("map-edge").all()}
        assert edges == {("slope", "parabola"), ("sine", "harmonic")}, edges
        shot(page, shots / f"plan/{browser_name}-goal-map.png", guard)
        node(page, "sine").click()
        sheet = page.get_by_test_id("goal-step")
        text = sheet.inner_text()
        assert "Sine and the unit circle" in text and "Opens" in text and "Harmonic motion" in text, text
        sheet.get_by_role("button", name="I know this").click()
        sheet.get_by_role("button", name="Undo “I know this”").wait_for()
        assert node(page, "sine").get_attribute("data-state") == "settled"
        assert progress(page) == "Remembered 1 of 4"
        page.reload(wait_until="load")
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        assert node(page, "sine").get_attribute("data-state") == "settled", "the mark is kept"
        node(page, "sine").click()
        sheet.get_by_role("button", name="Undo “I know this”").click()
        sheet.get_by_role("button", name="I know this").wait_for()
        assert node(page, "sine").get_attribute("data-state") == "learning"
        assert progress(page) == "Remembered 0 of 4"
        sheet.get_by_role("button", name="Open topic").click()
        on_route(page, "lesson")
        assert page.locator("h1").inner_text() == "Sine and the unit circle"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_own_goal_in_a_folder_with_a_test_date(launch, origin, shots, browser_name):
    """Without a model the learner writes the steps; the goal shows its folder's test date."""
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="plan/route")
    try:
        page.get_by_role("button", name="New folder").first.click()
        page.get_by_test_id("folder-name").fill("January test")
        page.get_by_role("radio", name="Mathematics", exact=True).check()
        page.get_by_test_id("folder-date").fill("2027-01-05")
        page.get_by_test_id("folder-save").click()
        page.get_by_test_id("folder-save").wait_for(state="hidden")

        goto(page, origin, "plan/route")
        page.locator("summary", has_text="Switch goals").click()
        page.get_by_role("button", name="New goal").click()
        editor = page.get_by_test_id("goal-editor")
        editor.get_by_label("What do you want to be able to do?").fill("Pass the derivative test")
        editor.get_by_label("Folder").select_option(label="January test")
        editor.get_by_role("button", name="Write my own steps").click()  # it opens the first step
        editor.get_by_role("textbox", name="Step 1", exact=True).fill("Slope of a curve")
        editor.get_by_role("button", name="Add step").click()
        editor.get_by_role("textbox", name="Step 2", exact=True).fill("Chain rule")
        editor.locator("summary", has_text="Builds on").click()
        editor.get_by_role("checkbox", name="Slope of a curve").check()
        editor.get_by_role("button", name="Save plan").click()
        editor.wait_for(state="hidden")

        assert page.locator("h1").inner_text() == "Pass the derivative test"
        head = page.get_by_test_id("plan-strip").inner_text()
        assert "January test" in head and "Test on" in head and "2027" in head, head
        assert page.get_by_test_id("route-stop").locator("strong").all_inner_texts() == ["Slope of a curve", "Chain rule"]
        assert page.get_by_role("button", name="Weekly plan and checks").count() == 0, "the weekly plan is the built-in goal's"
        shot(page, shots / f"plan/{browser_name}-goal-own.png", guard)

        page.get_by_test_id("next-step").get_by_role("button", name="Start the session").click()
        on_route(page, "lesson")
        page.get_by_test_id("own-topic").wait_for()
        assert "Slope of a curve" in page.get_by_test_id("learner-message").inner_text()

        goto(page, origin, "plan/route")
        assert page.locator("h1").inner_text() == "Pass the derivative test", "the chosen goal is remembered"
        page.locator("summary", has_text="Switch goals").click()
        page.get_by_role("button", name="Delete this plan").click()
        page.get_by_role("dialog").get_by_role("button", name="Delete this plan").click()
        page.get_by_role("heading", level=1, name="Math for robotics").wait_for()
        guard.check()
    finally:
        ctx.close()


# ------------------------------------------------------------------ layout at every viewport


@pytest.mark.parametrize("browser_name,viewport", params(*BROWSERS, viewports=VIEWPORTS))
def test_plan_views_at_every_viewport(launch, origin, shots, browser_name, viewport):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=viewport, route="plan/map", theme="dark")
    w, h = viewport
    try:
        for view in ("Map", "Plan"):
            switch(page, view)
            wait_settled(page, 300)
            assert not horizontal_overflow(page), f"goal {view}: {horizontal_overflow(page)}"
            assert page.locator("h1").count() == 1
            if browser_name == "chromium":
                shot(page, shots / f"plan/{browser_name}-{w}x{h}-goal-{view.lower()}.png", guard)
        open_weekly(page, "map")
        for view in ("Map", "Route", "Confidence"):
            switch(page, view)
            wait_settled(page, 300)
            assert not horizontal_overflow(page), f"{view}: {horizontal_overflow(page)}"
            assert page.locator("h1").count() == 1
            # Landscape phone: the page head stays small so the first content is visible (M2).
            if h <= 480:
                top = page.evaluate(
                    "document.querySelector('[data-testid=plan-strip], [data-testid=plan-view]').getBoundingClientRect().top"
                )
                assert top < h * 0.6, f"{view}: content starts at {top} of {h}"
            if browser_name == "chromium":
                shot(page, shots / f"plan/{browser_name}-{w}x{h}-{view.lower()}.png", guard)
        guard.check(f"{browser_name} {w}x{h}")
    finally:
        ctx.close()


# ------------------------------------------------------------------ the next step


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_next_step_strip_has_no_art_and_continues(launch, origin, shots, browser_name):
    ctx, page, guard = plan(launch, origin, browser_name, "plan/route", theme="light")
    try:
        step = page.get_by_test_id("next-step")
        assert step.locator(".title").inner_text() == "Evaluate the shifted curve"
        assert "Next step" in step.inner_text() and "Shifting a parabola" in step.inner_text()
        assert page.get_by_test_id("plan-strip").locator("img, canvas, video, picture").count() == 0
        # Only the button arrow: no decorative drawing.
        assert step.locator("svg").count() == 1
        assert schedule(page) == "Math for robotics · 4 days a week, 30 min"
        assert page.get_by_test_id("plan-horizon").inner_text().split() == ["~2", "weeks"]
        # One primary action on the screen.
        assert page.locator("#main .btn.primary:visible").count() == 1
        shot(page, shots / f"plan/{browser_name}-route-light.png", guard)
        step.get_by_role("button", name="Continue").click()
        on_route(page, "lesson")
        assert page.locator("h1").inner_text() == "Shifting a parabola"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_next_step_is_marked_on_the_map_and_opened_by_continue(launch, origin, browser_name):
    """One square of the map carries the ring: the task Continue opens."""
    ctx, page, guard = plan(launch, origin, browser_name, "plan/map")
    try:
        node(page, "parabola").locator("[data-category]").first.wait_for()
        marked = page.locator("[data-testid=map-canvas] [data-next]")
        assert marked.count() == 1
        task = marked.get_attribute("data-task")
        assert node(page, "parabola").locator(f"[data-next][data-task={task}]").count() == 1
        assert marked.evaluate("e => getComputedStyle(e).outlineStyle") == "solid"
        title = page.get_by_test_id("next-step").locator(".title").inner_text()
        # The same fact in words, for a screen reader.
        described = node(page, "parabola").evaluate(
            "e => document.getElementById(e.getAttribute('aria-describedby')).textContent"
        )
        assert f"Next step: {title}" in described and "Builds on Slope of a line" in described, described
        page.get_by_test_id("next-step").get_by_role("button", name="Continue").click()
        on_route(page, "lesson")
        page.wait_for_function(
            "id => document.querySelector('[data-testid=question]')?.dataset.task === id", arg=task
        )
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_sheet_notes_opens_the_lesson_notes(launch, origin, browser_name):
    """Notes leads to the place where they are written: the lesson with its Notes panel open."""
    ctx, page, guard = plan(launch, origin, browser_name, "plan/map")
    try:
        open_topic(page, "parabola").get_by_role("button", name="Notes").click()
        on_route(page, "lesson")
        notes = page.locator("[data-testid=notes-panel]")
        page.wait_for_selector("[data-testid=notes-panel][data-state=open]")
        wait_settled(page)
        assert page.locator("h1").inner_text() == "Shifting a parabola"
        assert notes.evaluate("n => n.contains(document.activeElement)"), active(page)
        page.keyboard.press("Escape")
        page.wait_for_selector("[data-testid=notes-panel][data-state=closed]", state="attached")
        assert notes.evaluate("n => n.inert")
        assert active(page)["heading"], f"focus after the panel: {active(page)}"
        # The request is used once: coming back to the thread does not reopen the panel.
        unfold_builtin(page)
        page.locator("[data-testid=sidebar] [data-topic=slope] [data-testid=builtin-open]").click()
        page.locator("[data-testid=sidebar] [data-topic=parabola] [data-testid=builtin-open]").click()
        wait_settled(page)
        assert page.locator("[data-testid=notes-panel]").get_attribute("data-state") == "closed"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_route_quick_check_opens_the_exam(launch, origin, browser_name):
    ctx, page, guard = plan(launch, origin, browser_name)
    try:
        row(page, "Quick check").click()
        on_route(page, "practice/training")
        assert page.locator("h1").inner_text() == "Quick check"
        # Answering can start at once: focus is on the first item's control (its kind comes
        # from the pack, stage 02).
        assert page.evaluate("() => !!document.activeElement?.closest('[data-testid=exam]')"), active(page)
        guard.check()
    finally:
        ctx.close()


# ------------------------------------------------------------------ the route (D15, D-54)


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_route_states_and_the_current_topic(launch, origin, browser_name):
    ctx, page, guard = plan(launch, origin, browser_name)
    try:
        stops = page.locator("[data-testid=route-week] [data-testid=route-stop]")
        stops.first.locator("[data-category]").first.wait_for()
        states = [(s.get_attribute("data-topic"), s.get_attribute("data-state")) for s in stops.all()]
        assert states == [("slope", "done"), ("parabola", "progress"), ("sine", "new"), ("harmonic", "after")], states
        # The state is words, not only a mark or a colour.
        words = [s.get_by_test_id("route-state").inner_text() for s in stops.all()]
        assert words == ["Solved", "2 of 5 solved", "Not started", "After Sine and the unit circle"], words
        assert page.locator("[data-testid=route-week] h2").all_inner_texts()[:2] == ["Done", "This week"]
        # Squares replace progress bars, and no percentage is shown.
        assert page.locator("#main [role=progressbar]").count() == 0
        assert "%" not in page.get_by_test_id("route").inner_text()
        # Only the current topic is open, with its tasks and Continue.
        expanded = [s.get_attribute("data-topic") for s in stops.all() if s.locator(".toggle").get_attribute("aria-expanded") == "true"]
        assert expanded == ["parabola"], expanded
        assert stop(page, "parabola").get_by_text("Current", exact=True).count() == 1
        assert stop(page, "parabola").get_by_test_id("route-task").count() == len(pack("parabola")["tasks"])
        # A closed topic names each square; its tasks are out of the tab order.
        squares = stop(page, "slope").get_by_role("img")
        assert squares.count() == len(pack("slope")["tasks"])
        assert squares.first.get_attribute("aria-label") == "Slope from two points: First try"
        assert stop(page, "sine").get_by_role("button", name="Open topic").count() == 0
        toggle = stop(page, "sine").locator(".toggle")
        toggle.focus()
        page.keyboard.press("Enter")
        assert toggle.get_attribute("aria-expanded") == "true"
        assert active(page)["text"] == "Sine and the unit circle"
        wait_settled(page)  # the opening topic still moves its button
        stop(page, "sine").get_by_role("button", name="Open topic").click()
        on_route(page, "lesson")
        assert page.locator("h1").inner_text() == "Sine and the unit circle"
        goto(page, origin, "plan/route")
        open_weekly(page)
        stop(page, "parabola").get_by_role("button", name="Continue").click()
        on_route(page, "lesson")
        assert page.locator("h1").inner_text() == "Shifting a parabola"
        guard.check()
    finally:
        ctx.close()


# ------------------------------------------------------------------ facts of a topic (D17)


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_topic_facts_without_zero_rows_and_the_delayed_check(launch, origin, browser_name):
    ctx, page, guard = plan(launch, origin, browser_name, "plan/map")
    try:
        # A delayed check unlocks 24 h after a topic was solved: the seeded slope answers are
        # real and recent, so the page clock runs 26 h ahead.
        now = page.evaluate("Date.now()")
        page.clock.install(time=datetime.fromtimestamp(now / 1000 + 26 * 3600, tz=timezone.utc))
        goto(page, origin, "plan/route")
        open_weekly(page, "map")
        sheet = open_topic(page, "sine")
        # An untouched topic has no line of zeros.
        assert sheet.get_by_test_id("topic-fact").count() == 0
        assert sheet.get_by_text("0", exact=True).count() == 0
        assert sheet.get_by_test_id("delayed-check").count() == 0
        page.keyboard.press("Escape")
        sheet.wait_for(state="hidden")
        sheet = open_topic(page, "parabola")
        assert sheet.get_by_test_id("topic-fact").inner_text() == "2 of 5 steps · attempts: 4, hint used"
        assert sheet.get_by_test_id("delayed-check").count() == 0
        page.keyboard.press("Escape")
        sheet.wait_for(state="hidden")
        # The one topic that unlocked offers its delayed check, and starts it.
        sheet = open_topic(page, "slope")
        assert sheet.get_by_test_id("topic-fact").inner_text() == "5 of 5 steps · solved on the first try"
        sheet.get_by_role("button", name="Start delayed check").click()
        on_route(page, "practice/training")
        page.get_by_test_id("exam").wait_for()
        guard.check()
    finally:
        ctx.close()


# ------------------------------------------------------------------ the map: pan, zoom, keyboard


def view_of(page) -> tuple[float, float, float]:
    """(x, y, k) of the one transformed layer of the map."""
    return tuple(
        page.evaluate(
            """() => { const m = new DOMMatrix(getComputedStyle(document.querySelector('[data-testid=map-layer]')).transform);
              return [m.e, m.f, m.a] }"""
        )
    )


def inside_canvas(page, topic) -> bool:
    canvas = page.get_by_test_id("map-canvas").bounding_box()
    box = node(page, topic).bounding_box()
    return (
        box["x"] >= canvas["x"] - 1
        and box["y"] >= canvas["y"] - 1
        and box["x"] + box["width"] <= canvas["x"] + canvas["width"] + 1
        and box["y"] + box["height"] <= canvas["y"] + canvas["height"] + 1
    )


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_map_pans_and_zooms_by_pointer(launch, origin, browser_name):
    ctx, page, guard = plan(launch, origin, browser_name, "plan/map", reduced_motion="reduce")
    try:
        node(page, "parabola").locator("[data-category]").first.wait_for()
        wait_settled(page)
        canvas = page.get_by_test_id("map-canvas").bounding_box()
        # An empty corner of the canvas.
        x, y = canvas["x"] + 30, canvas["y"] + 30
        start = view_of(page)
        page.mouse.move(x, y)
        page.mouse.down()
        page.mouse.move(x + 80, y + 50, steps=5)
        page.mouse.up()
        dragged = view_of(page)
        assert abs(dragged[0] - start[0] - 80) < 6 and abs(dragged[1] - start[1] - 50) < 6, (start, dragged)
        # A drag that begins on a node pans and opens nothing.
        box = node(page, "sine").bounding_box()
        page.mouse.move(box["x"] + 40, box["y"] + 20)
        page.mouse.down()
        page.mouse.move(box["x"] - 20, box["y"] + 20, steps=5)
        page.mouse.up()
        wait_settled(page, 200)
        assert page.locator("dialog[open]").count() == 0
        assert view_of(page)[0] < dragged[0] - 40
        # The wheel pans; with Ctrl it zooms; the buttons zoom and fit.
        page.mouse.move(x, y)
        before = view_of(page)
        page.mouse.wheel(0, 40)
        page.wait_for_function(
            "y => new DOMMatrix(getComputedStyle(document.querySelector('[data-testid=map-layer]')).transform).f < y", arg=before[1]
        )
        assert view_of(page)[2] == before[2]
        page.keyboard.down("Control")
        page.mouse.wheel(0, 40)
        page.keyboard.up("Control")
        page.wait_for_function(
            "k => new DOMMatrix(getComputedStyle(document.querySelector('[data-testid=map-layer]')).transform).a < k", arg=before[2]
        )
        k = view_of(page)[2]
        page.get_by_role("button", name="Zoom in").click()
        wait_settled(page, 100)
        assert view_of(page)[2] > k
        k = view_of(page)[2]
        page.get_by_role("button", name="Zoom out").click()
        wait_settled(page, 100)
        assert view_of(page)[2] < k
        page.get_by_role("button", name="Fit the map").click()
        wait_settled(page, 100)
        for topic in ("slope", "parabola", "sine", "harmonic", "ohm", "powers-of-two", "binary-search"):
            assert inside_canvas(page, topic), topic
        # Without motion the layer does not glide.
        assert page.get_by_test_id("map-layer").evaluate("e => parseFloat(getComputedStyle(e).transitionDuration)") <= 0.001
        # Two fingers: apart zooms in.
        k = view_of(page)[2]
        page.evaluate(
            """([x, y]) => { const c = document.querySelector('[data-testid=map-canvas]');
              const send = (type, id, dx) => c.dispatchEvent(new PointerEvent(type,
                { pointerId: id, pointerType: 'touch', button: 0, clientX: x + dx, clientY: y, bubbles: true }));
              send('pointerdown', 11, 0); send('pointerdown', 12, 100); send('pointermove', 12, 180);
              send('pointerup', 11, 0); send('pointerup', 12, 180) }""",
            [canvas["x"] + 100, canvas["y"] + 100],
        )
        wait_settled(page, 100)
        assert view_of(page)[2] > k * 1.3, (k, view_of(page))
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_map_keyboard(launch, origin, browser_name):
    ctx, page, guard = plan(launch, origin, browser_name, "plan/map", reduced_motion="reduce")
    try:
        node(page, "parabola").locator("[data-category]").first.wait_for()
        wait_settled(page)
        # Nodes are reached with Tab in reading order: a chain, then the next one.
        nodes = page.locator("[data-testid=map-node]")
        order = [n.get_attribute("data-id") for n in nodes.all()]
        assert order[:4] == ["slope", "parabola", "sine", "harmonic"], order
        node(page, "slope").focus()
        focused = lambda: page.evaluate("document.activeElement.dataset.id")  # noqa: E731
        for key, want in (("ArrowRight", "parabola"), ("ArrowDown", "harmonic"), ("ArrowLeft", "sine"), ("ArrowUp", "slope"),
                          ("ArrowUp", "slope"), ("End", order[-1]), ("Home", "slope")):
            page.keyboard.press(key)
            assert focused() == want, (key, focused())
        # Browser shortcuts stay the browser's.
        for combo in ("Control+End", "Control+Home", "Alt+ArrowRight", "Meta+End"):
            page.keyboard.press(combo)
            assert focused() == "slope", combo
        def press(key):
            page.keyboard.press(key)
            wait_settled(page, 100)

        k = view_of(page)[2]
        press("+")
        assert view_of(page)[2] > k
        press("-")
        assert abs(view_of(page)[2] - k) < 0.01
        for _ in range(6):
            press("+")
        # Zoomed in, a focused node is brought into view.
        press("End")
        assert inside_canvas(page, focused()), focused()
        press("Home")
        assert inside_canvas(page, "slope")
        press("0")
        assert inside_canvas(page, "binary-search")
        # Enter opens the sheet, Escape closes it and returns to the node.
        page.keyboard.press("Enter")
        page.locator("[data-testid=topic-sheet] [data-testid=task-node]").first.wait_for()
        wait_settled(page)
        assert active(page)["inDialog"] and active(page)["testid"] == "task-node", active(page)
        page.keyboard.press("Escape")
        page.locator("dialog[open]").wait_for(state="hidden")
        assert focused() == "slope", active(page)
        assert current_route(page) == "plan/map"
        guard.check()
    finally:
        ctx.close()


# ------------------------------------------------------------------ the sheet: graph and diagnosis


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_sheet_graph_and_diagnosis(launch, origin, shots, browser_name):
    """Answers given in an earlier window keep their verdict and date; no value is invented."""
    ctx, page, guard = plan(launch, origin, browser_name, "plan/map")
    try:
        sheet = open_topic(page, "parabola")
        tasks = pack("parabola")["tasks"]
        assert sheet.get_by_test_id("task-node").count() == len(tasks)
        assert sheet.locator("[data-testid=graph-link]").count() == sum(len(t.get("requires", [])) for t in tasks)
        assert "Choose a task" in sheet.inner_text()
        sheet.locator("[data-testid=task-node][data-id=vertex-x]").click()
        diagnosis = sheet.get_by_test_id("task-diagnosis")
        assert diagnosis.locator("h3").inner_text() == "Read the vertex"
        assert "Assisted: Right with a hint or a worked step" in diagnosis.inner_text()
        past = diagnosis.get_by_test_id("past-answer")
        assert [p.get_attribute("data-correct") for p in past.all()] == ["true", "false"]
        assert past.nth(0).locator(".answer").inner_text() == "Right · 1 hint"
        assert past.nth(1).locator(".answer").inner_text() == "Not right"
        assert "What went wrong:" in past.nth(1).inner_text()
        assert past.nth(0).locator("time").inner_text()
        shot(page, shots / f"plan/{browser_name}-diagnosis.png", guard)
        # "Builds on" walks to the earlier task; its button is gone, so the heading takes focus.
        diagnosis.get_by_test_id("builds-on").click()
        assert diagnosis.locator("h3").inner_text() == "Move the vertex"
        assert active(page)["text"] == "Move the vertex", active(page)
        sheet.get_by_role("button", name="Practice").click()
        on_route(page, "practice/training")
        page.get_by_test_id("exam").wait_for()
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_sheet_shows_an_answer_given_in_this_window(launch, origin, browser_name):
    ctx, page, guard = plan(launch, origin, browser_name, "lesson")
    try:
        open_lesson(page, origin, "parabola")
        task_id = page.locator("[data-testid=question][data-task]").get_attribute("data-task")
        task = next(t for t in pack("parabola")["tasks"] if t["id"] == task_id)
        wrong, _ = wrong_value(task)
        enter(page, "parabola", task["answer"], wrong)
        page.locator("[data-testid=feedback-wrong]").wait_for()
        page.locator("[data-testid=sidebar]").get_by_role("button", name="Map", exact=True).click()
        on_route(page, "plan/map")
        # The goal's map opens the step; the step leads on to the tasks of the topic (D-119).
        node(page, "parabola").click()
        page.get_by_test_id("goal-step").get_by_role("button", name="Knowledge map").click()
        sheet = page.locator("[data-testid=topic-sheet]")
        sheet.locator(f"[data-testid=task-node][data-id={task_id}]").click()
        answer = sheet.get_by_test_id("past-answer").first.locator(".answer").inner_text()
        assert answer == f"Not right: {str(wrong).replace('-', '−')}", answer
        guard.check()
    finally:
        ctx.close()


# ------------------------------------------------------------------ views and the legend


@pytest.mark.parametrize("browser_name", params("chromium", "webkit"))
@pytest.mark.parametrize("viewport,tab", [((1440, 900), "map"), ((393, 873), "route")], ids=["desktop", "phone"])
def test_plan_opens_on_the_view_that_fits(launch, origin, browser_name, viewport, tab):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=viewport, route="plan", touch=viewport[0] < 800)
    try:
        assert current_route(page) == f"plan/{tab}"
        # The goal page calls its route "Plan" (D-119).
        name = {"map": "Map", "route": "Plan"}[tab]
        assert page.get_by_role("radio", name=name, exact=True).get_attribute("aria-checked") == "true"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_switching_views_on_a_phone(launch, origin, browser_name):
    """The switch stays on screen while the route scrolls; the map takes the whole height; the
    chosen view is remembered."""
    ctx, page, guard = plan(launch, origin, browser_name, "plan/route", (393, 873), touch=True)
    try:
        group = page.get_by_role("radiogroup", name="Plan view")
        top = group.bounding_box()["y"]
        page.locator("#main .row", has_text="Final check").scroll_into_view_if_needed()
        assert abs(group.bounding_box()["y"] - top) < 12, "the switch scrolled away"
        group.get_by_role("radio", name="Route").focus()
        page.keyboard.press("ArrowLeft")
        assert current_route(page) == "plan/map"
        assert active(page)["text"] == "Map"
        assert page.get_by_test_id("plan-strip").count() == 0
        frame = page.get_by_test_id("map-canvas").bounding_box()
        assert frame["width"] == 393 and frame["height"] > 873 * 0.7, frame
        assert not horizontal_overflow(page)
        page.reload(wait_until="load")
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        # The view is remembered; a reload comes back to the goal page's map (D-119).
        assert current_route(page) == "plan/map"
        assert page.get_by_role("radio", name="Map", exact=True).get_attribute("aria-checked") == "true"
        switch(page, "Plan")
        open_weekly(page, "route")
        switch(page, "Confidence")
        assert current_route(page) == "plan/confidence"
        assert page.get_by_role("region", name="Confidence and results").is_visible()
        assert page.get_by_test_id("plan-strip").count() == 1
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_legend_popover(launch, origin, browser_name):
    ctx, page, guard = plan(launch, origin, browser_name, "plan/map")
    try:
        legend = page.get_by_test_id("map-legend")
        assert not legend.is_visible(), "no permanent legend"
        button = page.get_by_role("button", name="What the squares mean")
        button.focus()
        page.keyboard.press("Enter")
        legend.wait_for(state="visible")
        assert legend.locator("li .name").all_inner_texts() == [
            "Delayed transfer", "First try", "After retries", "Assisted", "Not yet", "No evidence",
        ]
        assert legend.locator("li svg").count() == 6
        box = legend.bounding_box()
        assert box["x"] >= 0 and box["x"] + box["width"] <= 1440, box
        page.keyboard.press("Escape")
        legend.wait_for(state="hidden")
        assert active(page)["label"] == "What the squares mean", active(page)
        # A square says what it is on hover too.
        node(page, "slope").locator("[data-category]").first.hover()
        page.locator("#atlas-tooltip").wait_for(state="visible")
        assert page.locator("#atlas-tooltip").inner_text() == "Slope from two points: First try"
        guard.check()
    finally:
        ctx.close()


# ------------------------------------------------------------------ Edit plan sheet (D-53)


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("viewport", [(1440, 900), (393, 873)], ids=["desktop", "phone"])
def test_edit_preview_apply_undo(launch, origin, shots, browser_name, viewport):
    ctx, page, guard = plan(launch, origin, browser_name, "plan/route", viewport, touch=viewport[0] < 800)
    w, h = viewport
    try:
        before = schedule(page)
        assert before == "Math for robotics · 4 days a week, 30 min"
        sheet = open_edit(page)
        box = page.locator("[data-testid=sheet-panel]:visible").bounding_box()
        if w >= 800:
            assert abs(box["x"] + box["width"] - w) < 1 and abs(box["height"] - h) < 1, f"not a right sheet: {box}"
        else:
            assert abs(box["y"] + box["height"] - h) < 1 and abs(box["width"] - w) < 1, f"not a bottom sheet: {box}"
        if w >= 800:
            assert active(page)["tag"] == "input", "focus starts on the goal field"
        else:
            assert active(page)["tag"] != "input", "no keyboard pops up on a phone"
        shot(page, shots / f"plan/{browser_name}-{w}x{h}-sheet-edit.png", guard)

        # Nothing changes before Apply, and Cancel leaves the plan alone.
        choose_goal(sheet, "Algorithms and growth")
        set_days(sheet, 5)
        sheet.get_by_role("button", name="Cancel").click()
        sheet.wait_for(state="hidden")
        assert schedule(page) == before
        assert page.get_by_role("button", name="Undo plan change").count() == 0

        # Edit, preview, apply.
        sheet = open_edit(page)
        assert sheet.get_by_label("What is your goal?").input_value() == "Math for robotics", "form resets on every opening"
        assert sheet.get_by_test_id("plan-days").inner_text() == "4 days"
        choose_goal(sheet, "Algorithms and growth")
        set_days(sheet, 5)
        sheet.get_by_role("radio", name="45", exact=True).click()
        sheet.get_by_role("button", name="Preview plan").click()
        page.get_by_role("dialog", name="Preview plan").wait_for(state="visible")
        wait_settled(page)
        assert active(page)["tag"] == "h3", "focus moves to the preview heading"
        weeks = sheet.get_by_role("list", name="Weekly path").locator("li")
        assert weeks.count() == 5
        texts = [t.replace("\n", " ") for t in weeks.all_inner_texts()]
        assert texts[0].startswith("Week 1") and "Powers of two" in texts[0], texts
        assert "Final assessment" in texts[4]
        assert "four" not in sheet.inner_text().lower(), "counts come from the data"
        assert "5 days × 45 min · 225 min each week" in sheet.inner_text()
        assert "191 min for study, 34 min kept free." in sheet.inner_text()
        assert "keeps your history" in sheet.inner_text()
        shot(page, shots / f"plan/{browser_name}-{w}x{h}-sheet-preview.png", guard)
        assert schedule(page) == before, "preview must not change the plan"
        sheet.get_by_role("button", name="Apply plan").click()
        sheet.wait_for(state="hidden")
        wait_settled(page)
        assert schedule(page) == "Algorithms and growth · 5 days a week, 45 min"
        toast = page.locator("[data-testid=toast]")
        assert toast.inner_text().startswith("Plan updated")
        assert stop(page, "powers-of-two").get_by_text("Current", exact=True).count() == 1
        assert stop(page, "slope").get_attribute("data-state") == "done"
        shot(page, shots / f"plan/{browser_name}-{w}x{h}-applied.png", guard)

        # A started topic stays open to the learner wherever the new path puts it.
        parabola = stop(page, "parabola")
        assert parabola.get_attribute("data-state") == "progress"
        parabola.locator(".toggle").click()
        assert parabola.get_by_role("button", name="Open topic").count() == 1

        # Undo from the toast; focus lands on Edit plan, not on a removed button (E8).
        toast.get_by_role("button", name="Undo").click()
        wait_settled(page, 200)
        assert active(page)["label"] == "Edit plan", active(page)
        assert schedule(page) == before
        assert "Plan change undone" in page.locator("[data-testid=toast]").inner_text()
        assert page.get_by_role("button", name="Undo plan change").count() == 0
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_header_undo_keeps_focus_and_escape_discards(launch, origin, browser_name):
    ctx, page, guard = plan(launch, origin, browser_name, "plan/map")
    try:
        sheet = open_edit(page)
        set_days(sheet, 6)
        page.keyboard.press("Escape")
        sheet.wait_for(state="hidden")
        assert active(page)["label"] == "Edit plan", "focus returns to the opener"
        assert schedule(page).startswith("Math for robotics · 4 days")

        sheet = open_edit(page)
        set_days(sheet, 6)
        sheet.get_by_role("button", name="Preview plan").click()
        # Back keeps the entered values; the sheet title follows the step.
        sheet.get_by_role("button", name="Back to edit").click()
        assert sheet.get_by_test_id("plan-days").inner_text() == "6 days"
        assert active(page)["tag"] == "input", "focus returns to the form"
        sheet.get_by_role("button", name="Preview plan").click()
        sheet.get_by_role("button", name="Apply plan").click()
        sheet.wait_for(state="hidden")
        wait_settled(page)
        assert schedule(page).startswith("Math for robotics · 6 days")
        # The persistent Undo outlives the toast; focus moves to Edit plan when it goes.
        page.get_by_role("button", name="Undo plan change").click()
        wait_settled(page, 200)
        assert schedule(page).startswith("Math for robotics · 4 days")
        assert active(page)["label"] == "Edit plan", active(page)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_double_apply_keeps_the_undo_snapshot(launch, origin, browser_name):
    """A double click on Apply placement applies once: Undo still restores the order from before
    (review finding 2; Apply plan is disabled once applied, Apply placement relies on the guard)."""
    ctx, page, guard = plan(launch, origin, browser_name)
    try:
        row(page, "Placement check").click()
        page.wait_for_function("document.querySelector('[data-testid=shell]').dataset.route === 'practice/training'")
        # A placement check of the current topic (parabola), graded by the core.
        finish_exam(page, "parabola")
        page.get_by_role("button", name="Preview placement").click()
        page.get_by_role("dialog", name="Preview placement").wait_for(state="visible")
        sheet = page.locator("dialog[open]")
        wait_settled(page)
        sheet.get_by_role("button", name="Apply placement").dblclick()
        sheet.wait_for(state="hidden")
        wait_settled(page)
        assert topic_order(page) == AFTER_PLACEMENT
        page.get_by_role("button", name="Undo plan change").click()
        page.wait_for_function("() => document.querySelectorAll('[data-testid=route-week] [data-testid=route-stop]')[1]?.dataset.topic === 'parabola'")
        assert topic_order(page) == ROBOTICS
        # Applied once: one undo is back at the starting plan, nothing older is left.
        wait_settled(page)
        assert page.get_by_role("button", name="Undo plan change").count() == 0
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_unchanged_plan_cannot_be_applied(launch, origin, browser_name):
    ctx, page, guard = plan(launch, origin, browser_name)
    try:
        sheet = open_edit(page)
        sheet.get_by_role("button", name="Preview plan").click()
        assert sheet.get_by_role("button", name="Apply plan").is_disabled()
        assert "This is your current plan" in sheet.inner_text()
        guard.check()
    finally:
        ctx.close()


# ------------------------------------------------------------------ placement (reference DESIGN.md)


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_placement_check_preview_and_apply(launch, origin, shots, browser_name):
    ctx, page, guard = plan(launch, origin, browser_name)
    try:
        row(page, "Placement check").click()
        page.wait_for_function("document.querySelector('[data-testid=shell]').dataset.route === 'practice/training'")
        assert page.locator("h1").inner_text() == "Placement check"
        # The current topic of the plan (parabola), one answer wrong: 4 of 5 still passes.
        finish_exam(page, "parabola", wrong=(0,))
        assert page.get_by_role("heading", name="4 of 5 correct").is_visible()
        page.get_by_role("button", name="Preview placement").click()
        page.get_by_role("dialog", name="Preview placement").wait_for(state="visible")
        sheet = page.locator("dialog[open]")
        wait_settled(page)
        assert page.locator("h1").inner_text() == "Plan & Map"
        order = [t.split("\n")[1] for t in sheet.get_by_role("list", name="Weekly path").locator("li").all_inner_texts()]
        assert order == ["Slope of a line", "Sine and the unit circle", "Harmonic motion", "Shifting a parabola"], order
        assert sheet.get_by_text("Passed", exact=True).count() == 1
        shot(page, shots / f"plan/{browser_name}-placement-sheet.png", guard)
        sheet.get_by_role("button", name="Apply placement").click()
        sheet.wait_for(state="hidden")
        wait_settled(page)
        assert page.locator("[data-testid=toast]").inner_text().startswith("Placement order applied")
        assert "Topics you passed moved to the end of the plan." in page.get_by_test_id("route-lead").inner_text()
        assert topic_order(page) == AFTER_PLACEMENT
        page.locator("[data-testid=toast]").get_by_role("button", name="Undo").click()
        page.wait_for_function("() => document.querySelectorAll('[data-testid=route-week] [data-testid=route-stop]')[1]?.dataset.topic === 'parabola'")
        assert topic_order(page) == ROBOTICS
        guard.check()
    finally:
        ctx.close()


# ------------------------------------------------------------------ touch and contrast (E3, E8)


@pytest.mark.parametrize("browser_name", params("chromium", "webkit"))
def test_plan_hit_areas_on_touch(launch, origin, browser_name):
    ctx, page, guard = plan(launch, origin, browser_name, "plan/route", (393, 873), touch=True)
    try:
        probe = """sel => [...document.querySelectorAll(sel)]
              .filter(e => { const r = e.getBoundingClientRect(); const s = getComputedStyle(e);
                return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && (r.height < 43.5 || r.width < 43.5)
                  && !e.closest('[inert]') && !e.closest('[data-testid=sidebar]') && !e.closest('[data-testid=header]') })
              .map(e => (e.getAttribute('aria-label') || e.innerText).trim() + ' ' + Math.round(e.getBoundingClientRect().width) + 'x' + Math.round(e.getBoundingClientRect().height))"""
        for view in ("Route", "Map", "Confidence"):
            switch(page, view)
            wait_settled(page, 300)
            small = page.evaluate(probe, "main button, main a")
            assert not small, f"{view}: hit areas below 44 px: {small}"
        switch(page, "Map")
        open_topic(page, "parabola").locator("[data-testid=task-node][data-id=vertex-x]").click()
        small = page.evaluate(probe, "dialog[open] button")
        assert not small, f"topic sheet: {small}"
        page.keyboard.press("Escape")
        page.locator("dialog[open]").wait_for(state="hidden")
        switch(page, "Route")
        open_edit(page)
        small = page.evaluate(probe, "dialog[open] label.choice, dialog[open] button")
        assert not small, small
        guard.check()
    finally:
        ctx.close()


@pytest.mark.xdist_group("chromium")
@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("viewport", [(360, 800), (1440, 900)], ids=["360", "1440"])
def test_axe_plan_states(launch, origin, theme, viewport):
    """Every view, the legend, the topic sheet and each step of the plan sheet: zero WCAG 2.1
    A/AA violations."""
    ctx, page, guard = plan(launch, origin, "chromium", "plan/map", viewport, theme=theme, bypass_csp=True)
    try:
        failures = []

        def check(where):
            wait_settled(page)
            v = run_axe(page)
            if v:
                failures.append(f"[{where}]\n{fmt(v)}")

        for view in ("Map", "Route", "Confidence"):
            switch(page, view)
            check(view)
        switch(page, "Map")
        page.get_by_test_id("evidence-help").click()
        check("legend")
        page.keyboard.press("Escape")
        sheet = open_topic(page, "parabola")
        check("topic sheet")
        sheet.locator("[data-testid=task-node][data-id=vertex-x]").click()
        check("diagnosis")
        page.keyboard.press("Escape")
        sheet.wait_for(state="hidden")
        switch(page, "Route")
        for step in ("edit", "preview", "new", "new-chosen", "placement"):
            if step == "placement":
                page.keyboard.press("Escape")
                page.get_by_role("dialog").wait_for(state="hidden")
                row(page, "Placement check").click()
                finish_exam(page, "parabola")  # the current topic, graded by the core
                page.get_by_role("button", name="Preview placement").click()
                page.get_by_role("dialog", name="Preview placement").wait_for(state="visible")
            elif step == "edit":
                page.get_by_role("button", name="Edit plan").click()
                page.get_by_role("dialog", name="Edit plan").wait_for(state="visible")
            elif step == "preview":
                set_days(page.get_by_role("dialog"), 5)
                page.get_by_role("button", name="Preview plan").click()
                page.get_by_role("dialog", name="Preview plan").wait_for(state="visible")
            elif step == "new":
                page.get_by_role("button", name="Back to edit").click()
                type_goal(page.get_by_role("dialog"), "Pass calculus I")
                page.get_by_role("button", name="Preview plan").click()
                page.get_by_role("dialog", name="Preview plan").wait_for(state="visible")
            elif step == "new-chosen":
                # A goal with a matching topic: its checkbox and the starting weeks.
                page.get_by_role("button", name="Back to edit").click()
                type_goal(page.get_by_role("dialog"), "Understand voltage and resistance")
                page.get_by_role("button", name="Preview plan").click()
                page.get_by_role("dialog", name="Preview plan").wait_for(state="visible")
                page.get_by_role("checkbox", name="Ohm’s law").wait_for(state="visible")
            check(f"sheet {step}")
        assert not failures, "\n".join(failures)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_free_text_goal_matches_a_built_in_goal(launch, origin, browser_name):
    """Typing a built-in goal in any letter case plans it; the suggestion chips fill the field."""
    ctx, page, guard = plan(launch, origin, browser_name)
    try:
        sheet = open_edit(page)
        suggestions = sheet.get_by_role("group", name="Built-in goals").get_by_role("button")
        assert suggestions.all_inner_texts() == [
            "How a neural network learns", "Calculus from the start", "Algorithms",
            "Math for robotics", "Physics and electronics", "Algorithms and growth",
        ]
        assert suggestions.nth(3).get_attribute("aria-pressed") == "true"
        type_goal(sheet, "  algorithms   AND growth ")
        assert suggestions.nth(5).get_attribute("aria-pressed") == "true", "a typed built-in goal matches its chip"
        sheet.get_by_label("What is your goal?").press("Enter")  # Enter previews
        page.get_by_role("dialog", name="Preview plan").wait_for(state="visible")
        assert sheet.get_by_test_id("plan-new-topic").count() == 0
        assert sheet.get_by_role("list", name="Weekly path").locator("li").count() == 5
        assert sheet.get_by_role("heading", name="Algorithms and growth").is_visible()
        sheet.get_by_role("button", name="Apply plan").click()
        sheet.wait_for(state="hidden")
        wait_settled(page)
        assert schedule(page).startswith("Algorithms and growth · 4 days")
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("viewport", [(1440, 900), (393, 873)], ids=["desktop", "phone"])
def test_custom_goal_without_a_match_can_be_applied_with_no_topics(launch, origin, shots, browser_name, viewport):
    """A goal no built-in topic matches says so plainly and can still be applied: the plan holds
    the goal with no built-in topics, and the text speaks to the learner, not about build stages."""
    ctx, page, guard = plan(launch, origin, browser_name, "plan/route", viewport, touch=viewport[0] < 800)
    w, h = viewport
    try:
        before = schedule(page)
        sheet = open_edit(page)
        sheet.get_by_role("button", name="Preview plan").wait_for(state="visible")
        type_goal(sheet, "")
        assert sheet.get_by_role("button", name="Preview plan").is_disabled(), "an empty goal cannot be previewed"
        type_goal(sheet, "Learn conversational Spanish")
        sheet.get_by_role("button", name="Preview plan").click()
        page.get_by_role("dialog", name="Preview plan").wait_for(state="visible")
        wait_settled(page)
        text = sheet.inner_text()
        assert sheet.get_by_role("heading", name="Learn conversational Spanish").is_visible()
        note = sheet.get_by_test_id("plan-new-topic").inner_text()
        assert "Your tutor will build lessons for this goal once a model is connected" in note, note
        assert "no week-by-week plan" in note
        assert "stage" not in text.lower() and "05b" not in text, text
        assert sheet.get_by_role("list", name="Weekly path").count() == 0, "no invented week-by-week plan"
        assert "Final assessment" not in text
        # Nothing matches the words of the goal: no unrelated pick is forced.
        assert sheet.get_by_role("checkbox").count() == 0 and sheet.get_by_role("radio").count() == 0
        none = sheet.get_by_test_id("plan-no-match").inner_text()
        assert "No built-in topic matches this goal" in none and "You can still apply it" in none, none
        assert "Apply to keep this goal with no built-in topics yet." in text
        assert sheet.get_by_role("button", name="Apply plan").is_enabled()
        shot(page, shots / f"plan/{browser_name}-{w}x{h}-sheet-new-topic.png", guard)

        sheet.get_by_role("button", name="Apply plan").click()
        sheet.wait_for(state="hidden")
        wait_settled(page)
        assert schedule(page).startswith("Learn conversational Spanish · 4 days a week")
        lead = page.get_by_test_id("route-lead").inner_text()
        assert "No built-in topics match “Learn conversational Spanish” yet" in lead, lead
        assert "once a model is connected" in lead and "stage" not in lead.lower(), lead
        step = page.get_by_test_id("next-step").inner_text()
        assert "No lessons for this goal yet" in step and "once a model is connected" in step, step
        assert page.get_by_test_id("plan-horizon").count() == 0, "no horizon without topics"
        assert page.locator("[data-testid=route-week]").count() == 0, "no built-in topics in the path"
        # Nothing to continue, place or assess: no actions that could only fail (review finding).
        assert page.get_by_text("No topics in this path yet").is_visible()
        assert page.get_by_test_id("next-step").get_by_role("button").count() == 0
        assert page.get_by_role("button", name="Placement check").count() == 0
        assert page.get_by_role("heading", name="Checks").count() == 0
        assert page.locator("[data-testid=toast]").inner_text().startswith("Plan updated")
        shot(page, shots / f"plan/{browser_name}-{w}x{h}-new-topic-applied.png", guard)
        switch(page, "Map")
        node(page, "slope").wait_for()
        assert page.locator("[data-testid=map-node].outside").count() == 7, "built-in topics stay, quiet"
        switch(page, "Route")

        # The Edit plan sheet reopens with the typed goal; Undo restores the built-in plan.
        sheet = open_edit(page)
        assert sheet.get_by_label("What is your goal?").input_value() == "Learn conversational Spanish"
        sheet.get_by_role("button", name="Cancel").click()
        sheet.wait_for(state="hidden")
        page.get_by_role("button", name="Undo plan change").click()
        wait_settled(page)
        assert schedule(page) == before
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params("chromium"))
def test_custom_goal_lists_only_matching_topics(launch, origin, browser_name):
    """"Closest built-in topics" are the topics whose words appear in the goal (the start screen's
    matcher); each can be kept or left out, and a goal with every topic left out still applies."""
    ctx, page, guard = plan(launch, origin, browser_name)
    try:
        sheet = open_edit(page)
        type_goal(sheet, "Understand voltage and resistance")
        sheet.get_by_role("button", name="Preview plan").click()
        page.get_by_role("dialog", name="Preview plan").wait_for(state="visible")
        boxes = sheet.get_by_role("checkbox")
        assert boxes.count() == 1, "only Ohm's law matches the words voltage and resistance"
        assert sheet.get_by_role("checkbox", name="Ohm’s law").is_checked()
        assert sheet.get_by_test_id("plan-no-match").count() == 0
        starting = sheet.get_by_role("list", name="Starting point topics").locator("li")
        assert starting.count() == 1 and "Ohm" in starting.first.inner_text()
        # Leave it out: no topics, the plan still applies.
        boxes.first.uncheck()
        assert sheet.get_by_role("list", name="Starting point topics").count() == 0
        assert "Apply to keep this goal with no built-in topics yet." in sheet.inner_text()
        assert sheet.get_by_role("button", name="Apply plan").is_enabled()
        boxes.first.check()
        sheet.get_by_role("button", name="Apply plan").click()
        sheet.wait_for(state="hidden")
        wait_settled(page)
        lead = page.get_by_test_id("route-lead").inner_text()
        assert "Built-in topics related to “Understand voltage and resistance”" in lead, lead
        stops = page.locator("[data-testid=route-week] [data-testid=route-stop]")
        assert stops.count() == 1 and stops.first.get_attribute("data-topic") == "ohm"
        # Leaving the matching topic out says so, not that nothing matches.
        sheet = open_edit(page)
        type_goal(sheet, "Understand voltage")
        sheet.get_by_role("button", name="Preview plan").click()
        sheet.get_by_role("checkbox", name="Ohm’s law").uncheck()
        sheet.get_by_role("button", name="Apply plan").click()
        sheet.wait_for(state="hidden")
        wait_settled(page)
        lead = page.get_by_test_id("route-lead").inner_text()
        assert "You left out the built-in topics related to “Understand voltage”" in lead, lead
        # A goal that names a built-in one drops the notice.
        sheet = open_edit(page)
        choose_goal(sheet, "Physics and electronics")
        sheet.get_by_role("button", name="Preview plan").click()
        assert sheet.get_by_test_id("plan-new-topic").count() == 0
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params("chromium"))
def test_long_goal_wraps_and_the_schedule_stays_on_one_line(launch, origin, browser_name):
    """At 320 and 393 px a long goal wraps; "4 days a week, 30 min" never breaks inside."""
    for width in (320, 393):
        ctx, page, guard = plan(launch, origin, browser_name, "plan/route", (width, 873), touch=True)
        try:
            sheet = open_edit(page)
            type_goal(sheet, "Learn conversational Spanish with a tutor and pronounciationpracticewithoutanyspaces")
            sheet.get_by_role("button", name="Preview plan").click()
            page.get_by_role("dialog", name="Preview plan").wait_for(state="visible")
            sheet.get_by_role("button", name="Apply plan").click()
            sheet.wait_for(state="hidden")
            wait_settled(page)
            lines = page.evaluate(
                """() => ({ pace: document.querySelector('[data-testid=plan-pace] span').getClientRects().length,
                          goal: document.querySelector('[data-testid=plan-goal]').getBoundingClientRect().height })"""
            )
            assert lines["pace"] == 1 and lines["goal"] > 30, lines
            assert not horizontal_overflow(page), horizontal_overflow(page)
            guard.check()
        finally:
            ctx.close()

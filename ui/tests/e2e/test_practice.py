"""Practice (D2): the pages under the queue (practice by topic, past results), the shared Empty
state, the exam screen (segmented progress, numeric field without a spinner, Exit), Resume /
Discard after leaving, results and recap. The queue itself: ui/tests/learning."""

from __future__ import annotations

from datetime import datetime, timezone

import pytest

from answers import answer_exam_item, exam_cursor, exam_task, finish_exam, pack, wrong_value
from support import (
    BROWSERS,
    VIEWPORTS,
    active,
    current_route,
    goto,
    horizontal_overflow,
    open_app,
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


def practice(launch, origin, browser, route="practice/training", viewport=(1440, 900), **kw):
    return open_app(launch(browser), origin, viewport=viewport, route=route, **kw)


def row(page, name):
    return page.get_by_role("button", name=name, exact=True)


def sidebar(page, name):
    return page.locator("[data-testid=sidebar]").get_by_role("button", name=name, exact=True)


def answer_box(page):
    return page.get_by_label("Your answer")


def submit(page, text):
    box = answer_box(page)
    box.fill(text)
    box.press("Enter")


def start_quick(page):
    row(page, "Quick check").click()
    page.get_by_role("heading", level=1, name="Quick check").wait_for()


# Stage 02: a check runs over the pack of the plan's current topic, graded by the core. In the
# seeded starting state (conftest.make_seed) slope is done, so that topic is parabola; its
# items come in the run's own order, so the tests find an item by the input it asks for.
TOPIC = "parabola"
N = len(pack(TOPIC)["tasks"])
TEXT_INPUTS = ("numeric", "integer", "expression")


def item_input(page) -> str:
    return page.locator("[data-testid=exam]").get_attribute("data-input")


def next_item(page, right=True):
    """Answers the item on screen and waits for the next one (or the recap)."""
    before = exam_cursor(page)
    answer_exam_item(page, TOPIC, right=right)
    page.wait_for_function(
        """b => !!document.querySelector('#recap-heading') ||
          document.querySelector('[data-testid=exam] [role=progressbar]')?.getAttribute('aria-valuenow') !== b""",
        arg=before,
    )


def to_input(page, kinds=("numeric",)) -> int:
    """Answers items right until one asks for one of `kinds`; returns how many it answered."""
    n = 0
    while item_input(page) not in kinds:
        next_item(page)
        n += 1
    return n


def focus_in_exam(page) -> bool:
    return page.evaluate("() => !!document.activeElement?.closest('[data-testid=exam]')")


def later(page, hours=26):
    """Runs the page clock ahead: delayed transfer unlocks 24 h after a topic was solved."""
    now = page.evaluate("Date.now()")
    page.clock.install(time=datetime.fromtimestamp(now / 1000 + hours * 3600, tz=timezone.utc))


# ------------------------------------------------------------------ layout at every viewport


@pytest.mark.parametrize("browser_name,viewport", params(*BROWSERS, viewports=VIEWPORTS))
def test_practice_views_at_every_viewport(launch, origin, shots, browser_name, viewport):
    ctx, page, guard = practice(launch, origin, browser_name, viewport=viewport, theme="dark")
    w, h = viewport
    try:
        for name in ("training", "review", "results", "back"):
            if name == "review" or name == "back":
                page.get_by_test_id("back-to-queue").click()
                if name == "back":
                    page.get_by_test_id("other-training").click()
            elif name == "results":
                page.get_by_test_id("other-results").click()
            wait_settled(page, 300)
            assert not horizontal_overflow(page), f"{name}: {horizontal_overflow(page)}"
            if browser_name == "chromium" and name != "back":
                shot(page, shots / f"practice/{browser_name}-{w}x{h}-{name}.png", guard)
        start_quick(page)
        wait_settled(page, 300)
        assert not horizontal_overflow(page), horizontal_overflow(page)
        exit_box = page.get_by_role("button", name="Exit").bounding_box()
        assert exit_box and exit_box["x"] + exit_box["width"] <= w + 0.5 and exit_box["y"] >= 0
        # The number item (a scene item is taller and scrolls on a small phone).
        to_input(page)
        page.evaluate("window.scrollTo(0, 0)")
        wait_settled(page, 300)
        assert not horizontal_overflow(page), horizontal_overflow(page)
        # The field and the Next button stay in the viewport without scrolling past the question.
        if h > 480:
            nxt = page.locator("[data-testid=exam-next]").bounding_box()
            assert nxt["y"] + nxt["height"] <= h, f"Next below the fold: {nxt}"
        if browser_name == "chromium":
            shot(page, shots / f"practice/{browser_name}-{w}x{h}-exam.png", guard)
        guard.check(f"{browser_name} {w}x{h}")
    finally:
        ctx.close()


# ------------------------------------------------------------------ training and Empty (D-55)


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_training_sections(launch, origin, browser_name):
    ctx, page, guard = practice(launch, origin, browser_name)
    try:
        later(page)
        goto(page, origin, "practice/training")
        for name in ("Checks", "Due for review", "Delayed transfer", "Pick a topic"):
            assert page.get_by_role("heading", level=2, name=name).is_visible(), name
        assert row(page, "Quick check").is_visible() and row(page, "Exam").is_visible()
        # Parabola needed a hint: due for review. Slope unlocked its delayed transfer.
        review = page.locator("section", has=page.get_by_role("heading", name="Due for review"))
        assert "Shifting a parabola" in review.inner_text()
        transfer = page.locator("section", has=page.get_by_role("heading", name="Delayed transfer"))
        assert "Slope of a line" in transfer.inner_text() and "Ready" in transfer.inner_text()
        assert page.locator("[data-testid=paused-attempt]").count() == 0
        assert page.locator("[data-testid=empty]").count() == 0
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("viewport", [(1440, 900), (393, 873)], ids=["desktop", "phone"])
def test_results_empty_state_is_the_shared_row(launch, origin, shots, browser_name, viewport):
    ctx, page, guard = practice(launch, origin, browser_name, "practice/results", viewport, touch=viewport[0] < 800)
    try:
        empty = page.locator("[data-testid=empty]")
        assert empty.count() == 1
        assert empty.locator(".title").inner_text() == "No results yet"
        assert "Finished checks and exams appear here" in empty.locator(".line").inner_text()
        action = empty.get_by_role("button", name="Start a quick check")
        assert action.is_visible(), "the action says what it starts (D7)"
        # Text and action are not jammed together (D7, M10).
        t, a = empty.locator(".text").bounding_box(), action.bounding_box()
        assert (a["x"] - (t["x"] + t["width"]) >= 8) or (a["y"] - (t["y"] + t["height"]) >= 8), (t, a)
        shot(page, shots / f"practice/{browser_name}-{viewport[0]}-results-empty.png", guard)
        action.click()
        page.get_by_role("heading", level=1, name="Quick check").wait_for()
        guard.check()
    finally:
        ctx.close()


# ------------------------------------------------------------------ exam screen (D27)


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_exam_field_progress_and_exit(launch, origin, shots, browser_name):
    ctx, page, guard = practice(launch, origin, browser_name, theme="light")
    try:
        start_quick(page)
        # Segmented progress with a visible current segment: question 1 is not "0 %" (D27).
        bar = page.get_by_role("progressbar", name="Exam progress")
        assert bar.get_attribute("aria-valuetext") == f"Question 1 of {N}"
        segs = bar.locator(".seg")
        assert segs.count() == N
        assert segs.nth(0).get_attribute("class").count("now") == 1
        colours = segs.evaluate_all("els => els.map(e => getComputedStyle(e).backgroundColor)")
        assert colours[0] != colours[1], "the current segment is marked"
        # Exit is a labelled button in the page head, not a bare word in the progress area.
        exit_btn = page.get_by_role("button", name="Exit")
        assert exit_btn.is_visible()
        assert "No hints" in page.locator(".subtitle").inner_text()
        assert focus_in_exam(page), "answering can start at once"

        # The number field of the pack's numeric task.
        n = to_input(page)
        box = answer_box(page)
        assert bar.get_attribute("aria-valuetext") == f"Question {n + 1} of {N}"
        assert box.get_attribute("type") == "text", "a number input would show a spinner"
        assert box.get_attribute("inputmode") == "decimal"
        assert box.get_attribute("autocomplete") == "off"
        assert active(page)["tag"] == "input", "typing can start at once"
        assert page.evaluate("getComputedStyle(document.getElementById('exam-answer')).appearance") in ("auto", "none", "textfield")
        shot(page, shots / f"practice/{browser_name}-exam-light.png", guard)

        # Empty and non-numeric answers are refused with a reason; the field keeps focus.
        box.press("Enter")
        assert page.get_by_role("alert").inner_text().startswith("Enter a number")
        assert box.get_attribute("aria-invalid") == "true"
        assert active(page)["tag"] == "input"
        box.fill("abc")
        box.press("Enter")
        assert page.get_by_role("alert").is_visible()
        # Typing clears the complaint at once.
        box.fill("1")
        assert box.get_attribute("aria-invalid") == "false"
        assert page.get_by_role("alert").count() == 0
        # Typographic minus and decimal comma are accepted (a wrong value, still an answer).
        submit(page, "−3,5")
        if n + 1 == N:  # the numeric item came last: the answer finished the check
            page.locator("#recap-heading").wait_for()
            guard.check()
            return
        page.wait_for_function(
            "t => document.querySelector('[role=progressbar]')?.getAttribute('aria-valuetext') === t", arg=f"Question {n + 2} of {N}"
        )
        assert page.get_by_role("alert").count() == 0
        # The new question is announced although focus stays in the exam.
        assert f"Question {n + 2} of {N}." in page.locator("[role=status][aria-live=polite]").first.inner_text()
        assert focus_in_exam(page)
        if item_input(page) in TEXT_INPUTS:
            assert answer_box(page).input_value() == "", "the next question starts empty"
            assert active(page)["tag"] == "input"
        while bar.get_attribute("aria-valuetext") != f"Question {N} of {N}":
            next_item(page)
        assert page.get_by_role("button", name="Finish").is_visible()
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params("chromium", "webkit"))
def test_minus_key_on_touch(launch, origin, browser_name):
    ctx, page, guard = practice(launch, origin, browser_name, viewport=(393, 873), touch=True)
    try:
        start_quick(page)
        to_input(page, ("numeric", "integer"))
        sign = page.get_by_role("button", name="Toggle minus sign")
        assert sign.is_visible()
        box = answer_box(page)
        box.fill("6")
        sign.click()
        assert box.input_value() == "−6"
        sign.click()
        assert box.input_value() == "6"
        assert active(page)["tag"] == "input", "the field keeps focus"
        # 16 px: the browser does not zoom the page on focus.
        assert page.evaluate("parseFloat(getComputedStyle(document.getElementById('exam-answer')).fontSize)") >= 16
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params("chromium"))
def test_minus_key_hidden_with_a_mouse(launch, origin, browser_name):
    ctx, page, guard = practice(launch, origin, browser_name)
    try:
        start_quick(page)
        to_input(page, ("numeric", "integer"))
        assert answer_box(page).is_visible()
        assert not page.get_by_role("button", name="Toggle minus sign").is_visible()
        guard.check()
    finally:
        ctx.close()


# ------------------------------------------------------------------ finish, recap, results


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_finish_recap_and_results(launch, origin, shots, browser_name):
    ctx, page, guard = practice(launch, origin, browser_name)
    try:
        start_quick(page)
        next_item(page)
        wrong_task = exam_task(page, TOPIC)
        wrong_given = wrong_value(wrong_task)[0]
        finish_exam(page, TOPIC, wrong=(1,))  # the second item gets the pack's misconception
        heading = page.get_by_role("heading", level=2, name=f"{N - 1} of {N} correct")
        heading.wait_for()
        assert active(page)["text"].startswith(f"{N - 1} of {N} correct"), "the summary takes focus"
        # The live region holds the full result (E8).
        assert page.get_by_test_id("practice-live").inner_text() == f"Quick check finished: {N - 1} of {N} correct."
        items = page.get_by_test_id("recap-item")
        assert items.count() == N
        assert [i.get_attribute("data-correct") for i in items.all()] == ["true", "false"] + ["true"] * (N - 2)
        wrong = items.nth(1)
        text = wrong.inner_text()
        assert wrong_task["prompt"] in text
        assert "Your answer" in text and "Correct answer" in text
        if isinstance(wrong_given, (int, float)) and not isinstance(wrong_given, bool):
            assert str(wrong_given).replace("-", "−") in text, (wrong_given, text)
        assert len(wrong.locator(".why").inner_text()) > 10, "worked explanation next to the answer"
        assert "incorrect" in text, "state is also words, not only colour"
        assert items.nth(0).inner_text().count("Correct answer") == 0
        shot(page, shots / f"practice/{browser_name}-recap.png", guard)

        page.get_by_role("button", name="All results").click()
        page.get_by_role("heading", level=1, name="Past results").wait_for()
        page.wait_for_function("document.activeElement?.matches('h1[data-page-heading]')")
        assert active(page)["text"] == "Past results", active(page)
        assert page.get_by_test_id("empty").count() == 0
        results = page.locator("#main .row")
        assert results.count() == 1
        assert "Quick check" in results.first.inner_text() and f"{N - 1} of {N}" in results.first.inner_text()
        assert "Shifting a parabola" in results.first.inner_text(), "a check is about one topic"
        row(page, "Quick check").click()
        page.get_by_role("heading", level=2, name=f"{N - 1} of {N} correct").wait_for()
        # Open lesson from an explanation.
        page.get_by_test_id("recap-item").nth(1).get_by_role("button", name="Open lesson").click()
        page.wait_for_function("document.querySelector('[data-testid=shell]').dataset.route === 'lesson'")
        assert page.locator("h1").inner_text() == "Shifting a parabola"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_delayed_transfer_and_topic_review_are_single_question(launch, origin, browser_name):
    """Delayed transfer (named for D2's single question): the solved topic's items that cannot be
    guessed (no choice or true/false), no hints, scored at the end by the core."""
    ctx, page, guard = practice(launch, origin, browser_name)
    try:
        later(page)
        goto(page, origin, "practice/training")
        transfer = page.locator("section", has=page.get_by_role("heading", name="Delayed transfer"))
        transfer.get_by_role("button", name="Slope of a line", exact=True).click()
        page.get_by_role("heading", level=1, name="Delayed transfer").wait_for()
        unguessable = [t for t in pack("slope")["tasks"] if t["answer"]["kind"] not in ("choice", "boolean")]
        assert page.get_by_role("progressbar", name="Exam progress").locator(".seg").count() == len(unguessable)
        assert "No hints" in page.locator(".subtitle").inner_text()
        assert page.locator("#exam-question").inner_text() in [t["prompt"] for t in unguessable]
        finish_exam(page, "slope")
        page.get_by_role("heading", level=2, name=f"{len(unguessable)} of {len(unguessable)} correct").wait_for()
        guard.check()
    finally:
        ctx.close()


# ------------------------------------------------------------------ Resume / Discard (D28)


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_exit_then_resume_or_discard(launch, origin, shots, browser_name):
    ctx, page, guard = practice(launch, origin, browser_name)
    try:
        start_quick(page)
        n = to_input(page)  # items before the number item are answered right
        answer_box(page).fill("12")  # an unsent draft survives
        page.get_by_role("button", name="Exit").click()
        # Not a fresh page: the attempt is offered back, focus lands on Resume (M17, E8).
        paused = page.get_by_test_id("paused-attempt")
        paused.wait_for()
        assert page.locator("h1").inner_text() == "Practice by topic", "Exit returns to where it started"
        assert "Quick check paused" in paused.inner_text()
        assert f"Question {n + 1} of {N}" in paused.inner_text()
        assert active(page)["text"] == "Resume"
        shot(page, shots / f"practice/{browser_name}-paused.png", guard)

        # The attempt also survives leaving the screen entirely.
        sidebar(page, "Plan & Map").click()
        page.wait_for_function("document.querySelector('[data-testid=shell]').dataset.route.startsWith('plan')")
        page.get_by_test_id("nav-practice").click()
        page.wait_for_function("document.querySelector('[data-testid=shell]').dataset.route === 'practice/review'")
        assert page.get_by_test_id("paused-attempt").is_visible(), "the queue offers it too"

        page.get_by_role("button", name="Resume").click()
        page.get_by_role("heading", level=1, name="Quick check").wait_for()
        assert page.get_by_role("progressbar", name="Exam progress").get_attribute("aria-valuetext") == f"Question {n + 1} of {N}"
        assert answer_box(page).input_value() == "12"
        assert active(page)["tag"] == "input"

        # Discard asks first; Keep working leaves it as it was.
        page.get_by_role("button", name="Exit").click()
        page.get_by_role("button", name="Discard", exact=True).click()
        dialog = page.get_by_role("dialog", name="Discard this attempt?")
        dialog.wait_for(state="visible")
        wait_settled(page)
        assert active(page)["text"] == "Keep working"
        shot(page, shots / f"practice/{browser_name}-discard-dialog.png", guard)
        page.keyboard.press("Escape")
        dialog.wait_for(state="hidden")
        assert page.get_by_test_id("paused-attempt").is_visible()
        assert active(page)["text"] == "Discard"
        page.get_by_role("button", name="Discard", exact=True).click()
        dialog.wait_for(state="visible")
        wait_settled(page)
        dialog.get_by_role("button", name="Discard attempt").click()
        dialog.wait_for(state="hidden")
        wait_settled(page)
        assert page.get_by_test_id("paused-attempt").count() == 0
        assert page.get_by_test_id("practice-live").inner_text() == "Attempt discarded."
        assert active(page)["heading"], f"focus goes to the page heading: {active(page)}"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_starting_over_a_paused_attempt_asks_first(launch, origin, browser_name):
    ctx, page, guard = practice(launch, origin, browser_name)
    try:
        start_quick(page)
        next_item(page)
        page.get_by_role("button", name="Exit").click()
        page.get_by_test_id("paused-attempt").wait_for()
        row(page, "Exam").click()
        dialog = page.get_by_role("dialog", name="Start a new attempt?")
        dialog.wait_for(state="visible")
        wait_settled(page)
        dialog.get_by_role("button", name="Keep working").click()
        dialog.wait_for(state="hidden")
        assert page.get_by_test_id("paused-attempt").is_visible()
        assert page.locator("h1").inner_text() == "Practice by topic"
        row(page, "Exam").click()
        dialog.wait_for(state="visible")
        wait_settled(page)
        dialog.get_by_role("button", name="Discard and start").click()
        dialog.wait_for(state="hidden")
        page.get_by_role("heading", level=1, name="Exam").wait_for()
        assert page.get_by_role("progressbar", name="Exam progress").locator(".seg").count() == N
        assert focus_in_exam(page)
        assert current_route(page) == "practice/training"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_replace_dialog_first_decision_holds(launch, origin, browser_name):
    """Keep working, then a quick click on Discard and start while the dialog closes: the paused
    attempt stays (review finding 3)."""
    ctx, page, guard = practice(launch, origin, browser_name)
    try:
        start_quick(page)
        next_item(page)
        page.get_by_role("button", name="Exit").click()
        page.get_by_test_id("paused-attempt").wait_for()
        row(page, "Exam").click()
        dialog = page.get_by_role("dialog", name="Start a new attempt?")
        dialog.wait_for(state="visible")
        wait_settled(page)
        keep = dialog.get_by_role("button", name="Keep working").bounding_box()
        replace = dialog.get_by_role("button", name="Discard and start").bounding_box()
        page.mouse.click(keep["x"] + keep["width"] / 2, keep["y"] + keep["height"] / 2)
        page.mouse.click(replace["x"] + replace["width"] / 2, replace["y"] + replace["height"] / 2)
        dialog.wait_for(state="hidden")
        wait_settled(page)
        assert page.locator("h1").inner_text() == "Practice by topic"
        assert page.get_by_test_id("paused-attempt").is_visible()
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_exam_started_from_results_is_paused_on_the_queue(launch, origin, browser_name):
    ctx, page, guard = practice(launch, origin, browser_name, "practice/results")
    try:
        page.get_by_test_id("empty").get_by_role("button", name="Start a quick check").click()
        page.get_by_role("heading", level=1, name="Quick check").wait_for()
        sidebar(page, "Plan & Map").click()
        page.get_by_test_id("nav-practice").click()
        page.get_by_test_id("paused-attempt").wait_for()
        assert current_route(page) == "practice/review"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params("chromium"))
def test_live_region_repeats_identical_results(launch, origin, browser_name):
    ctx, page, guard = practice(launch, origin, browser_name)
    try:
        live = page.get_by_test_id("practice-live")
        # Two runs with the same score: the second is announced again.
        for _ in range(2):
            start_quick(page)
            assert live.inner_text() == "", "a new attempt clears the last message"
            finish_exam(page, TOPIC)
            page.get_by_role("heading", level=2, name=f"{N} of {N} correct").wait_for()
            assert live.inner_text() == f"Quick check finished: {N} of {N} correct."
            page.get_by_role("button", name="All results").click()
            page.get_by_test_id("back-to-queue").click()
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_leaving_by_the_sidebar_pauses_the_exam(launch, origin, browser_name):
    ctx, page, guard = practice(launch, origin, browser_name)
    try:
        row(page, "Exam").click()
        page.get_by_role("heading", level=1, name="Exam").wait_for()
        sidebar(page, "Models").click()
        page.wait_for_function("document.querySelector('[data-testid=shell]').dataset.route.startsWith('lab')")
        page.get_by_test_id("nav-practice").click()
        page.get_by_test_id("paused-attempt").wait_for()
        assert "Exam paused" in page.get_by_test_id("paused-attempt").inner_text()
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params("chromium", "webkit"))
def test_practice_hit_areas_on_touch(launch, origin, browser_name):
    ctx, page, guard = practice(launch, origin, browser_name, viewport=(393, 873), touch=True)
    try:
        js = """() => [...document.querySelectorAll('[role=tabpanel] button, main button, main input')]
          .filter(e => { const r = e.getBoundingClientRect(); const s = getComputedStyle(e);
            return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && (r.height < 43.5 || r.width < 43.5)
              && !e.closest('[data-testid=sidebar]') && !e.closest('[data-testid=header]') })
          .map(e => (e.getAttribute('aria-label') || e.innerText || e.id).trim() + ' ' + Math.round(e.getBoundingClientRect().width) + 'x' + Math.round(e.getBoundingClientRect().height))"""
        assert not page.evaluate(js), page.evaluate(js)
        page.get_by_test_id("back-to-queue").click()
        page.get_by_test_id("other-practice").wait_for()
        assert not page.evaluate(js), page.evaluate(js)
        start_quick(page)
        # Every item of the check (each answer kind of the pack, the scene slider included).
        for i in range(N):
            assert not page.evaluate(js), (item_input(page), page.evaluate(js))
            if i < N - 1:
                next_item(page)
        page.get_by_role("button", name="Exit").click()
        page.get_by_test_id("paused-attempt").wait_for()
        assert not page.evaluate(js), page.evaluate(js)
        guard.check()
    finally:
        ctx.close()


# ------------------------------------------------------------------ accessibility


@pytest.mark.xdist_group("chromium")
@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("viewport", [(360, 800), (1440, 900)], ids=["360", "1440"])
def test_axe_practice_states(launch, origin, theme, viewport):
    ctx, page, guard = practice(launch, origin, "chromium", viewport=viewport, theme=theme, bypass_csp=True)
    try:
        failures = []

        def scan(name):
            wait_settled(page, 300)
            v = run_axe(page)
            if v:
                failures.append(f"[{name}]\n{fmt(v)}")

        scan("training")
        page.get_by_test_id("back-to-queue").click()
        scan("queue")
        page.get_by_test_id("other-results").click()
        scan("results empty")
        page.get_by_test_id("back-to-queue").click()
        start_quick(page)
        scan("exam")
        to_input(page)
        page.locator("[data-testid=exam-next]").click()
        page.get_by_role("alert").wait_for()
        scan("exam invalid")
        page.get_by_role("button", name="Exit").click()
        page.get_by_test_id("paused-attempt").wait_for()
        scan("paused")
        page.get_by_role("button", name="Discard", exact=True).click()
        page.get_by_role("dialog", name="Discard this attempt?").wait_for(state="visible")
        scan("discard dialog")
        page.keyboard.press("Escape")
        page.get_by_role("dialog").wait_for(state="hidden")
        row(page, "Exam").click()
        page.get_by_role("dialog", name="Start a new attempt?").wait_for(state="visible")
        scan("replace dialog")
        page.get_by_role("button", name="Discard and start").click()
        page.get_by_role("heading", level=1, name="Exam").wait_for()
        finish_exam(page, TOPIC)
        page.get_by_role("heading", level=2, name=f"{N} of {N} correct").wait_for()
        scan("recap")
        page.get_by_role("button", name="All results").click()
        page.get_by_role("heading", level=1, name="Past results").wait_for()
        scan("results")
        assert not failures, "\n".join(failures)
        guard.check()
    finally:
        ctx.close()

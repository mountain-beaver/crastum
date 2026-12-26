"""Stage 04 UI through real controls, in Chromium, Firefox and WebKit: spaced review with
evidence, the empty queue, the knowledge map, calibration, the plan graph, a mixed check with
resume and discard, the lab prediction graded by the core, and delayed transfer after 24 h.
Every new view is also checked with axe."""

from __future__ import annotations

import json
import re
from datetime import datetime, timezone
from pathlib import Path

import pytest
from answers import answer_exam_item, enter, pack, per_browser, right_value, set_scene, wrong_value
from conftest import DAY, HOUR, app, store
from playwright.sync_api import expect
from support import BROWSERS, Guard, begin_review, goto, open_options, open_weekly, run_axe, wait_settled

ENGINES = per_browser(*BROWSERS)
ROOT = Path(__file__).resolve().parents[3]
NARROW = 736.5  # the card of one column (--start-max); two columns are wider (D-119)
TITLES = {
    "slope": "Slope of a line",
    "parabola": "Shifting a parabola",
    "sine": "Sine and the unit circle",
    "harmonic": "Harmonic motion",
}


# ---------------------------------------------------------------- helpers


def head(page) -> tuple[str, dict]:
    """The topic and pack task of the review item on screen."""
    item = page.locator("[data-testid=review-item]")
    item.wait_for(timeout=15000)
    topic = item.get_attribute("data-pack").split(".", 1)[1]
    task_id = item.get_attribute("data-task")
    return topic, next(x for x in pack(topic)["tasks"] if x["id"] == task_id)


def answer_review(page, right: bool = True) -> tuple[str, dict]:
    """Answers the head of the review queue through its controls and waits for the verdict."""
    topic, task = head(page)
    # Review asks a task again in another variant.
    asked = page.locator("[data-testid=review-item]").inner_text()
    a = next((v["answer"] for v in task.get("variants", []) if v["prompt"] in asked), task["answer"])
    value = right_value(a) if right else wrong_value(task)[0]
    check = "[data-testid=review-check]"
    if a["kind"] in ("choice", "boolean"):
        key = value if a["kind"] == "choice" else str(bool(value)).lower()
        open_options(page.locator("[data-testid=review-item]"))
        page.locator(f"[data-testid=review-item] [data-testid=choice][data-key='{key}']").click()
        page.locator(check).click()
    elif a["kind"] in ("numeric", "integer", "expression"):
        page.locator("[data-testid=review-item] [data-testid=answer-input]").fill(str(value).replace("-", "−") if a["kind"] != "expression" else value)
        page.locator(check).click()
    elif a["kind"] == "scene":
        set_scene(page, topic, value)
        page.locator(check).click()
    else:
        enter(page, topic, a, value, check=check)
    page.locator("[data-testid=review-verdict]").wait_for(timeout=15000)
    return topic, task


def set_evidence(page, confidence: int | None, reasoning: str | None, scope: str = ""):
    """Fills the evidence controls (D-62) through the keyboard and the mouse."""
    root = page.locator(f"{scope} [data-testid=evidence]".strip()).first
    toggle = root.locator("[data-testid=evidence-toggle]")
    radios = root.locator("[data-testid=evidence-confidence] [role=radio]")
    if confidence is not None:
        if not radios.count():
            toggle.click()
        radios.nth(confidence - 1).click()
    if reasoning is not None:
        if toggle.get_attribute("aria-expanded") != "true":
            toggle.click()
        root.locator("[data-testid=evidence-reasoning]").fill(reasoning)


RESULT_RIGHT = re.compile(r"(First try|Picked from options|Delayed transfer) · (in |tomorrow at )")


# Steps in on every queue request before the core reads it: `{limit: n}` sets the core's daily
# limit, null makes the read fail. `window.__restore()` takes it out again.
QUEUE_REQUEST = """extra => { const real = JSON.stringify; window.__restore = () => { JSON.stringify = real };
  JSON.stringify = (value, ...rest) => {
    if (!value || typeof value !== 'object' || !('day_start_utc' in value)) return real(value, ...rest)
    if (!extra) throw new Error('unreadable')
    return real({ ...value, ...extra }, ...rest)
  } }"""


def queued(page) -> int:
    """Items in the queue on screen."""
    return len((page.get_by_test_id("review").get_attribute("data-queue") or "").split())


def begin(page):
    """Takes everything from the choice Review opens on (D-118, D-119): it offers exactly the
    queue of the core."""
    page.locator("[data-testid=review-start]").wait_for(timeout=15000)
    begin_review(page, queued(page), 15000)


def used(page) -> str:
    """The daily limit line of the counter's popover (opened, read, closed again)."""
    page.get_by_test_id("review-today").click()
    text = page.get_by_test_id("day-popover").get_by_text("daily reviews used").inner_text()
    page.keyboard.press("Escape")
    return text


def evidence_records(page) -> list[dict]:
    return list(store(page).get("evidence", {}).values())


# ---------------------------------------------------------------- review


@pytest.mark.parametrize("browser_name", ENGINES)
def test_review_a_due_item_with_evidence(launch, origin, shots, browser_name):
    """Two and a half days later the seeded answers are due: one is answered with a
    confidence and a reason, the core grades it, and both survive a reload."""
    ctx, page, guard = app(launch(browser_name), origin, "practice/review", hours=60)
    try:
        today = page.get_by_test_id("review-today")
        begin(page)
        total = queued(page)
        expect(today).to_have_text(f"1 of {total}")
        assert used(page) == "0 of 20 daily reviews used"
        # The evidence is optional and quiet: one button, no controls until it is asked for.
        conf = page.locator("[data-testid=review-item] [data-testid=evidence-confidence]")
        assert conf.count() == 0
        assert page.locator("[data-testid=evidence-reasoning]").count() == 0
        page.locator("[data-testid=review-item] [data-testid=evidence-toggle]").press("Enter")
        assert conf.get_attribute("data-value") == ""
        # Keyboard: one tab stop, arrows choose, the chosen level is announced as checked.
        conf.locator("[role=radio]").first.focus()
        page.keyboard.press("ArrowRight")
        page.keyboard.press("ArrowRight")
        page.keyboard.press("ArrowRight")
        assert conf.get_attribute("data-value") == "4"
        assert conf.locator("[role=radio][aria-checked=true]").get_attribute("aria-label") == "4, Sure"
        assert conf.locator("[role=radio][tabindex='0']").count() == 1
        set_evidence(page, None, "Same as the lesson: read it off the formula.", "[data-testid=review-item]")
        assert run_axe(page) == []
        topic, task = answer_review(page, right=True)
        verdict = page.locator("[data-testid=review-verdict]")
        expect(verdict).to_have_attribute("data-correct", "true")
        expect(page.get_by_test_id("review-due")).to_have_text(RESULT_RIGHT)
        # The count follows the answer while the verdict is on screen.
        assert used(page) == "1 of 20 daily reviews used"
        page.screenshot(path=str(shots / f"review-verdict-{browser_name}.png"))
        assert run_axe(page) == []
        data = store(page)
        answers = list(data["review_answers"].values())
        assert len(answers) == 1 and answers[0]["task"] == task["id"] and answers[0]["pack"][0] == f"atlas.{topic}"
        rec = [e for e in data["evidence"].values() if e.get("attempt_id", "").startswith("a-") and e.get("confidence") == 4]
        assert rec and rec[0]["reasoning"] == "Same as the lesson: read it off the formula."
        # The next item; the count follows the core.
        page.get_by_test_id("review-next").click()
        expect(today).to_have_text(re.compile(r"\b2 of \d+"))
        page.reload()
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        begin(page)
        # A new choice starts a new portion (D-119): the answer of before is counted in the day.
        expect(page.get_by_test_id("review-today")).to_have_text(f"1 of {queued(page)}")
        assert used(page) == "1 of 20 daily reviews used"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_review_wrong_answer_shows_the_repair(launch, origin, browser_name):
    ctx, page, guard = app(launch(browser_name), origin, "practice/review", hours=60)
    try:
        begin(page)
        _, task = head(page)
        answer_review(page, right=False)
        expect(page.locator("[data-testid=review-verdict]")).to_have_attribute("data-correct", "false")
        expect(page.get_by_test_id("review-repair")).to_have_text(wrong_value(task)[1])
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_review_position_verdict_focus_and_the_finished_state(launch, origin, browser_name):
    """The card counts the queued items (not the unused daily slots), the verdict heading takes
    the focus and its announcement carries the repair, and finishing the queue moves the focus
    to the finished state instead of dropping it (review 04ui U1, U4, U9)."""
    ctx, page, guard = app(launch(browser_name), origin, "practice/review", hours=60)
    try:
        begin(page)
        total = queued(page)
        assert 1 < total < 20, total
        pos = page.get_by_test_id("review-today")
        expect(pos).to_have_text(f"1 of {total}")
        _, task = answer_review(page, right=False)
        # The verdict heading is focused: the repair and the explanation follow it.
        assert page.evaluate("document.activeElement.tagName + '|' + !!document.activeElement.closest('[data-testid=review-verdict]')") == "H2|true"
        expect(page.locator("[role=status]", has_text="Not yet. Back for review")).to_contain_text(wrong_value(task)[1])
        # A wrong answer brings its repair item forward, so the total follows the queue; the
        # position is always the answers given plus this one, of those plus what is queued.
        answered = 1
        while page.get_by_test_id("review-next").inner_text().strip() == "Next item":
            page.get_by_test_id("review-next").click()
            answered += 1
            page.locator("[data-testid=review-item]").wait_for()
            expect(pos).to_have_text(f"{answered} of {answered - 1 + queued(page)}")
            answer_review(page)
        expect(page.get_by_test_id("review-next")).to_have_text("Done for now")
        page.get_by_test_id("review-next").click()
        page.get_by_test_id("review-finished").wait_for()
        assert page.evaluate("document.activeElement.dataset.testid") == "review-finished"
        expect(page.locator("[role=status]", has_text="Review finished for now.")).to_have_count(1)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_a_restore_clears_what_the_review_screen_kept(launch, origin, browser_name):
    """A verdict left on screen, then the data is replaced by a backup of the profile before the
    answer: Review shows that profile's queue, not the old verdict (review 04ui S4)."""
    ctx, page, guard = app(launch(browser_name), origin, "practice/review", hours=60)
    try:
        before = store(page)
        body = {k: v for k, v in before.items() if k not in ("format", "version")}
        text = json.dumps({"format": "atlas-web-backup", "version": before["version"], "exported_utc": 1797466000000, "data": body})
        begin(page)
        total = queued(page)
        answer_review(page)
        assert used(page) == "1 of 20 daily reviews used"
        page.get_by_role("button", name="Settings").click()
        page.get_by_test_id("settings-nav-data").click()  # the rail of a wide window
        page.get_by_role("button", name="Import backup").focus()
        page.set_input_files("[data-testid=backup-file]", files=[{"name": "backup.json", "mimeType": "application/json", "buffer": text.encode()}])
        dlg = page.get_by_role("dialog", name="Import backup")
        dlg.wait_for(state="visible")
        wait_settled(page)
        dlg.get_by_role("button", name="Replace with backup").click()
        dlg.wait_for(state="hidden")
        assert store(page).get("review_answers", {}) == {}
        page.get_by_test_id("settings-close").click()  # back to Review, where Settings was opened
        expect(page.get_by_test_id("review-start")).to_be_visible()
        expect(page.get_by_test_id("review-verdict")).to_have_count(0)
        begin_review(page, total)
        expect(page.get_by_test_id("review-verdict")).to_have_count(0)
        expect(page.get_by_test_id("review-today")).to_have_text(re.compile(r"\b1 of \d+"))
        assert used(page) == "0 of 20 daily reviews used"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- the Review screen itself


@pytest.mark.parametrize("browser_name", ENGINES)
def test_progress_line_and_popover_never_name_what_is_coming(launch, origin, shots, browser_name):
    ctx, page, guard = app(launch(browser_name), origin, "practice/review", hours=60)
    try:
        begin(page)
        total = queued(page)
        line = page.get_by_test_id("day-progress")
        segments = line.locator("[data-state]")
        assert segments.evaluate_all("els => els.map(e => e.dataset.state)") == ["current"] + ["queued"] * (total - 1)
        box = line.bounding_box()
        main = page.locator("#main").bounding_box()
        assert 3 <= box["height"] <= 4 and box["width"] >= main["width"] - 20, (box, main)
        _, first = answer_review(page, right=False)
        expect(segments.first).to_have_attribute("data-state", "again")
        page.get_by_test_id("review-next").click()
        _, second = head(page)
        answer_review(page)
        page.get_by_test_id("review-next").click()
        _, upcoming = head(page)

        counter = page.get_by_test_id("review-today")
        counter.press("Enter")
        pop = page.get_by_test_id("day-popover")
        expect(pop).to_be_focused()
        rows = pop.get_by_test_id("day-answer")
        expect(rows).to_have_count(2)
        expect(rows.first).to_contain_text(first["title"])
        expect(rows.first).to_contain_text(re.compile(r"Again · (tomorrow|in )"))
        expect(rows.nth(1)).to_contain_text(re.compile(r"(First try|Picked from options|Delayed transfer) · "))
        text = pop.inner_text()
        assert upcoming["prompt"] not in text and upcoming["title"] not in text, text
        assert run_axe(page) == []
        page.screenshot(path=str(shots / f"review-popover-{browser_name}.png"))
        page.keyboard.press("Escape")
        expect(pop).to_have_count(0)
        expect(counter).to_be_focused()
        counter.press("Enter")
        page.mouse.click(1300, 700)
        expect(pop).to_have_count(0)
        expect(counter).to_be_focused()

        # After a reload the two answers are counted, without outcomes, and said so.
        page.reload()
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        begin(page)
        states = page.get_by_test_id("day-progress").locator("[data-state]").evaluate_all("els => els.map(e => e.dataset.state)")
        # The new portion lists only what is left (D-119).
        assert states == ["current"] + ["queued"] * (queued(page) - 1), states
        page.get_by_test_id("review-today").click()
        expect(page.get_by_test_id("day-earlier")).to_contain_text("2 earlier answers today are counted")
        expect(page.get_by_test_id("day-answer")).to_have_count(0)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_review_by_keyboard_with_the_ladder_and_the_spread(launch, origin, shots, browser_name):
    """Keyboard only. A short question stays a narrow card; the open explanation of a wrong
    answer widens it into two columns; the ladder shows nothing before it is asked."""
    ctx, page, guard = app(launch(browser_name), origin, "practice/review", hours=60)
    try:
        entry = page.get_by_test_id("review-start")
        entry.focus()
        page.keyboard.press("Enter")
        _, task = head(page)
        assert task["answer"]["kind"] in ("numeric", "integer", "expression"), task["answer"]["kind"]
        card = page.locator("form.card")
        assert card.bounding_box()["width"] <= NARROW
        assert page.get_by_test_id("review-repair").count() == 0
        field = page.locator("[data-testid=answer-input]")
        field.focus()
        page.keyboard.type(str(wrong_value(task)[0]))
        page.keyboard.press("Enter")
        verdict = card.locator("h2")
        expect(verdict).to_be_focused()
        expect(page.get_by_test_id("review-due")).to_have_text(re.compile(r"Again · (tomorrow at |in )"))
        expect(page.get_by_test_id("review-repair")).to_have_text(wrong_value(task)[1])
        why = page.get_by_test_id("ladder-explanation")
        expect(why).to_be_hidden()
        assert card.bounding_box()["width"] <= NARROW
        page.keyboard.press("Tab")
        explain = page.get_by_test_id("ladder-explain")
        expect(explain).to_be_focused()
        page.keyboard.press("Enter")
        expect(why).to_be_visible()
        assert explain.get_attribute("aria-expanded") == "true"
        wait_settled(page, 400)
        assert card.bounding_box()["width"] > NARROW
        ask, reply = card.locator(".ask").bounding_box(), card.locator(".reply").bounding_box()
        assert reply["x"] >= ask["x"] + ask["width"], (ask, reply)
        assert run_axe(page) == []
        page.screenshot(path=str(shots / f"review-ladder-{browser_name}.png"))
        page.keyboard.press("Tab")
        expect(page.get_by_role("button", name="Open topic")).to_be_focused()
        page.keyboard.press("Tab")
        expect(page.get_by_test_id("review-next")).to_be_focused()
        page.keyboard.press("Enter")
        page.locator("[data-testid=review-item]").wait_for()
        assert page.evaluate("!!document.activeElement.closest('[data-testid=review-item]')"), "the next answer takes focus"
        assert page.locator("form.card").bounding_box()["width"] <= NARROW
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_review_summary_counts_and_scene_spread(launch, origin, shots, browser_name):
    ctx, page, guard = app(launch(browser_name), origin, "practice/review", hours=60)
    try:
        widths = {}
        lines = []
        begin(page)
        for i in range(40):
            _, task = head(page)
            widths.setdefault(task["answer"]["kind"] == "scene", set()).add(page.locator("form.card").bounding_box()["width"] > NARROW)
            answer_review(page, right=i != 0)
            lines.append(page.get_by_test_id("review-due").inner_text())
            more = page.get_by_test_id("review-next").inner_text().strip() == "Next item"
            page.get_by_test_id("review-next").click()
            if not more:
                break
        assert widths == {True: {True}, False: {False}}, "only a model item spreads before the answer"
        done = page.get_by_test_id("review-finished")
        done.wait_for()
        expect(done).to_be_focused()
        # One answer of the portion was wrong: the end says so (D-119).
        expect(done.get_by_role("heading", name="We’ll practise this again")).to_be_visible()
        counted = {s.locator("dt").inner_text(): int(s.locator("dd").inner_text()) for s in done.get_by_test_id("sum").all()}
        given = [line.split(" · ")[0] for line in lines]
        for name in ("First try", "Picked from options", "Again"):
            assert counted[name] == given.count(name), (name, counted, given)
        assert counted.get("Delayed transfer", 0) == given.count("Delayed transfer"), (counted, given)
        expect(page.get_by_test_id("day-progress")).to_have_attribute("aria-valuetext", f"{len(lines)} of {len(lines)} answered")
        assert run_axe(page) == []
        page.screenshot(path=str(shots / f"review-summary-{browser_name}.png"))
        # A reload keeps the count and says that the results are not listed.
        page.reload()
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        expect(page.get_by_test_id("review-finished")).to_contain_text(f"{len(lines)} earlier answers today are counted")
        expect(page.get_by_test_id("sum")).to_have_count(0)
        page.get_by_role("button", name="Back to Start").click()
        page.wait_for_function("document.querySelector('[data-testid=shell]').dataset.route === 'start'")
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_phone_keyboard_keeps_field_and_check_and_drops_the_bottom_line(launch, origin, shots, browser_name):
    ctx, page, guard = app(launch(browser_name), origin, "practice/review", hours=60, viewport=(393, 873), touch=True)
    try:
        begin(page)
        other = page.get_by_test_id("other-practice")
        check = page.get_by_test_id("review-check")
        field = page.locator("[data-testid=answer-input]")
        # Start puts the learner in the answer at once (D-119); the bottom line is back when the
        # field is left.
        expect(field).to_be_focused()
        expect(other).to_be_hidden()
        field.blur()
        card = page.locator("form.card").bounding_box()
        assert check.bounding_box()["width"] >= card["width"] - 40, "Check is full width"
        expect(other).to_be_visible()
        field.focus()
        expect(other).to_be_hidden()
        # The keyboard takes the lower half.
        page.set_viewport_size({"width": 393, "height": 430})
        wait_settled(page, 300)
        for box in (field.bounding_box(), check.bounding_box()):
            assert box["y"] >= 0 and box["y"] + box["height"] <= 430.5, box
        page.screenshot(path=str(shots / f"review-keyboard-{browser_name}.png"))
        field.blur()
        expect(other).to_be_visible()
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_a_queue_that_cannot_be_read_says_so_and_retries(launch, origin, shots, browser_name):
    ctx, page, guard = app(launch(browser_name), origin, "lab/solids", hours=60)
    try:
        # The next reads of the queue fail on their way into the core.
        page.evaluate(QUEUE_REQUEST, None)
        page.get_by_test_id("nav-practice").click()
        error = page.get_by_test_id("review-load-error")
        expect(error.get_by_role("alert")).to_be_visible()
        expect(page.get_by_test_id("review-item")).to_have_count(0)
        assert run_axe(page) == []
        page.screenshot(path=str(shots / f"review-load-error-{browser_name}.png"))
        page.evaluate("window.__restore()")
        error.get_by_role("button", name="Retry").click()
        # The read comes back to the choice of what to review; its heading takes the focus (D-119).
        page.get_by_test_id("review-start").wait_for()
        assert page.evaluate("document.activeElement.matches('[data-testid=review] h2')"), "focus lands on the choice"
        begin(page)
        assert page.evaluate("!!document.activeElement.closest('[data-testid=review-item]')"), "focus lands on the item"
        expect(error).to_have_count(0)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_the_daily_limit_is_said_plainly(launch, origin, shots, browser_name):
    """A limit of one (the core's own parameter, set on the way in): after one answer the screen
    says how many wait, and does not call the day finished."""
    ctx, page, guard = app(launch(browser_name), origin, "lab/solids", hours=60)
    try:
        page.evaluate(QUEUE_REQUEST, {"limit": 1})
        page.get_by_test_id("nav-practice").click()
        begin(page)
        answer_review(page)
        page.get_by_test_id("review-next").click()
        done = page.get_by_test_id("review-finished")
        expect(done).to_be_focused()
        expect(done.get_by_role("heading", name="Daily limit reached")).to_be_visible()
        expect(done).to_contain_text(re.compile(r"\d+ more (is|are) due\. (It waits|They wait) for tomorrow\."))
        assert run_axe(page) == []
        page.screenshot(path=str(shots / f"review-limit-{browser_name}.png"))
        guard.check()
    finally:
        ctx.close()


def solve_first_task_now(page, origin, topic="slope", retry=False):
    """Solves the first task of a topic in the lesson, now: on the first try, or after one
    wrong answer (`retry`)."""
    from answers import open_lesson

    open_lesson(page, origin, topic)
    task = pack(topic)["tasks"][0]
    if retry:
        enter(page, topic, task["answer"], wrong_value(task)[0])
        page.locator("[data-testid=feedback-wrong]").wait_for()
    enter(page, topic, task["answer"], right_value(task["answer"]))
    page.locator("[data-testid=feedback-correct]").wait_for()
    return task


@pytest.mark.parametrize("browser_name", ENGINES)
def test_empty_queue_says_when_the_next_item_is_due(launch, origin, browser_name):
    """One task solved on the first try: nothing is due yet, and the queue and the Spaced review
    row say when it will be."""
    ctx, page, guard = app(launch(browser_name), origin, seeded=False)
    try:
        solve_first_task_now(page, origin)
        page.goto(f"{origin}/?route=practice/review")
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        empty = page.get_by_test_id("review-empty")
        expect(empty).to_contain_text("All caught up")
        expect(page.get_by_test_id("review-next-due")).to_have_text(
            re.compile(r"The next item is due (in \d+ (min|h)|tomorrow at \d\d:\d\d|in \d+ days, .+)\.")
        )
        # Nothing to count, and the topic just worked on is offered to go on with.
        expect(page.get_by_test_id("day-progress")).to_have_count(0)
        expect(page.get_by_test_id("review-today")).to_have_count(0)
        expect(page.get_by_test_id("review-finished").get_by_role("button", name="Slope of a line")).to_be_visible()
        assert run_axe(page) == []
        page.get_by_test_id("other-training").click()
        expect(page.get_by_text(re.compile(r"^Nothing due · next "))).to_be_visible()
        guard.check()
    finally:
        ctx.close()


def noon_hours() -> float:
    """Hours from now to today's local noon: whole days later is then a certain calendar day."""
    now = datetime.now()
    return (now.replace(hour=12, minute=0, second=0, microsecond=0) - now).total_seconds() / HOUR


def solved_at_noon(browser, origin) -> str:
    """The store after the first slope task was solved, on the first try, today at noon."""
    ctx, page, _ = app(browser, origin, seeded=False, hours=noon_hours() or 0.001)
    try:
        solve_first_task_now(page, origin)
        return page.evaluate("localStorage.getItem('atlas.store')")
    finally:
        ctx.close()


def review_after(browser, origin, solved: str, hours: float):
    """Review `hours` after that noon, on the data of then. (context, page, guard)"""
    ctx = browser.new_context(viewport={"width": 1440, "height": 900}, reduced_motion="reduce", bypass_csp=browser.browser_type.name == "webkit")
    ctx.add_init_script(f"if (!localStorage.getItem('atlas.store')) localStorage.setItem('atlas.store', {json.dumps(solved)})")
    page = ctx.new_page()
    # The same guard as every other context: no external request, no console error (a CSP
    # violation among them).
    guard = Guard(origin)
    guard.attach(page)
    page.clock.install(time=datetime.now(tz=timezone.utc).timestamp() + (noon_hours() + hours) * HOUR)
    goto(page, origin, "practice/review")
    page.get_by_test_id("review").and_(page.locator("[data-queue]")).wait_for()
    return ctx, page, guard


@pytest.mark.parametrize("browser_name", ENGINES)
def test_delayed_transfer_appears_only_after_24_hours(launch, origin, browser_name):
    """Solved on the first try: at 23 h and at 25 h no delayed transfer, for the card is not due;
    after two days it is there, with the line that says why. The clock is Playwright's, never a
    real wait."""
    browser = launch(browser_name)
    solved = solved_at_noon(browser, origin)
    for hours in (23, 25):
        ctx, page, guard = review_after(browser, origin, solved, hours)
        try:
            assert "delayed_transfer" not in (page.get_by_test_id("review").get_attribute("data-queue") or ""), hours
            expect(page.get_by_test_id("review-empty")).to_be_visible()
            guard.check()
        finally:
            ctx.close()
    ctx, page, guard = review_after(browser, origin, solved, 49)
    try:
        expect(page.get_by_test_id("review")).to_have_attribute("data-queue", re.compile("delayed_transfer"))
        begin(page)
        item = page.locator("[data-testid=review-item]")
        expect(item).to_have_attribute("data-kind", "delayed_transfer")
        reason = page.get_by_test_id("review-reason")
        expect(reason).to_have_text("Checking you still know this after a day")
        expect(reason).to_have_attribute("data-reason", "transfer")
        answer_review(page)
        expect(page.locator("[data-testid=review-verdict]")).to_have_attribute("data-grade", "delayed_transfer")
        assert list(store(page)["review_answers"].values())[-1]["kind"] == "delayed_transfer"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_a_miss_in_a_built_in_lesson_is_in_review_a_day_later_with_other_numbers(launch, origin, browser_name):
    """`?route=course/gradient-descent` refuses 1.7 for its first task, saying why, and accepts 2.3.
    The same day Review is empty; the next day the task is back with other numbers (D-113, D-122)."""
    browser = launch(browser_name)
    lesson = json.loads((ROOT / "packs" / "lessons" / "gradient-descent.json").read_text())
    base = lesson["tasks"][0]
    ctx, page, guard = app(browser, origin, "course/gradient-descent", seeded=False, hours=noon_hours() or 0.001)
    try:
        task = page.locator(f"[data-testid=course-task][data-task={base['id']}]")
        field = task.locator("[data-testid=answer-input]")
        field.fill("1.7")
        task.get_by_test_id("course-check").click()
        expect(task).to_have_attribute("data-state", "wrong")
        expect(task.get_by_test_id("course-said")).to_contain_text(base["misconceptions"][0]["repair"])
        field.fill("2.3")
        task.get_by_test_id("course-check").click()
        expect(task).to_have_attribute("data-state", "done")
        solved = page.evaluate("localStorage.getItem('atlas.store')")
        guard.check()
    finally:
        ctx.close()
    ctx, page, guard = review_after(browser, origin, solved, 0.1)
    try:
        assert not page.get_by_test_id("review").get_attribute("data-queue"), "nothing is due the same day"
        expect(page.get_by_test_id("review-empty")).to_be_visible()
        guard.check()
    finally:
        ctx.close()
    ctx, page, guard = review_after(browser, origin, solved, 24)
    try:
        assert page.get_by_test_id("review").get_attribute("data-queue") == "review"
        begin(page)
        item = page.locator("[data-testid=review-item]")
        expect(item).to_have_attribute("data-task", base["id"])
        asked = item.inner_text()
        shown = [v["prompt"] for v in base["variants"] if v["prompt"][:24] in asked]
        assert shown and base["prompt"] not in asked, asked
        assert re.findall(r"\d+", shown[0]) != re.findall(r"\d+", base["prompt"]), shown[0]
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- evidence in the lesson and the calibration


@pytest.mark.parametrize("browser_name", ENGINES)
def test_lesson_evidence_and_calibration_table(launch, origin, shots, browser_name):
    """Confidence before the verdict in the lesson, then Progress shows it against correctness."""
    from answers import open_lesson

    ctx, page, guard = app(launch(browser_name), origin)
    try:
        open_lesson(page, origin, "ohm")
        tasks = pack("ohm")["tasks"]
        page.locator("[data-testid=question][data-task]").wait_for()
        # Task 1 is the explorer; the evidence sits between the scene answer and Check.
        set_evidence(page, 5, "The current is the voltage over the resistance.")
        enter(page, "ohm", tasks[0]["answer"], right_value(tasks[0]["answer"]))
        page.locator("[data-testid=feedback-correct]").wait_for()
        page.locator("[data-testid=next-task]").click()
        page.wait_for_function("() => document.querySelector('[data-testid=question]')?.dataset.task === 'current'")
        # Sure but wrong, then unsure but right.
        set_evidence(page, 4, None)
        enter(page, "ohm", tasks[1]["answer"], wrong_value(tasks[1])[0])
        page.locator("[data-testid=feedback-wrong]").wait_for()
        # The controls are cleared after an answer and never change the verdict.
        expect(page.locator("[data-testid=evidence-confidence]")).to_have_attribute("data-value", "")
        set_evidence(page, 2, None)
        enter(page, "ohm", tasks[1]["answer"], right_value(tasks[1]["answer"]))
        page.locator("[data-testid=feedback-correct]").wait_for()
        recs = [e for e in evidence_records(page) if e["topic"] == "atlas.ohm"]
        assert sorted(e.get("confidence") for e in recs) == [2, 4, 5]
        assert any(e.get("reasoning") == "The current is the voltage over the resistance." for e in recs)

        page.goto(f"{origin}/?route=plan/confidence")
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        cal = page.get_by_test_id("calibration")
        cal.scroll_into_view_if_needed()
        table = page.get_by_test_id("calibration-table").locator("table")
        row = table.locator("tbody tr", has_text="Ohm’s law")
        expect(row).to_have_count(1)
        cells = [c.strip() for c in row.locator("th, td").all_inner_texts()]
        # Topic, answers, right, mean confidence, sure but wrong, unsure but right.
        assert cells == ["Ohm’s law", "3", "67%", "3.7 of 5", "1", "1"], cells
        # The chart: one bar per level with its share, and its table view.
        bars = page.locator("[data-testid=calibration-bar]")
        expect(bars).to_have_count(5)
        assert bars.nth(3).get_attribute("data-share") == "0" and bars.nth(4).get_attribute("data-share") == "100"
        assert bars.nth(0).get_attribute("aria-label") == "Confidence 1: no answers"
        # Variant A (owner delegated, D-70): an ideal mark per level and the answer count.
        expect(page.get_by_test_id("calibration-ideal")).to_have_count(5)
        assert bars.nth(4).get_attribute("aria-label").endswith(", ideal 100%")
        expect(bars.nth(0)).to_contain_text("n = 0")
        page.screenshot(path=str(shots / f"calibration-{browser_name}.png"))
        assert run_axe(page) == []
        page.get_by_role("radiogroup", name="Calibration view").get_by_role("radio", name="Table").click()
        levels = page.get_by_role("table", name="Share right at each confidence level, all topics")
        expect(levels.locator("tbody tr")).to_have_count(5)
        assert run_axe(page) == []
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- knowledge map


def colour(page, var: str) -> str:
    """A token's computed colour as the browser writes it (rgb)."""
    return page.evaluate(
        """v => { const e = document.createElement('i'); e.style.color = getComputedStyle(document.documentElement).getPropertyValue(v);
          document.body.append(e); const c = getComputedStyle(e).color; e.remove(); return c }""",
        var,
    )


def topic_map(page, topic):
    """The sheet of a topic, opened from its node on the map."""
    page.locator(f"[data-testid=map-node][data-id={topic}]").click()
    sheet = page.get_by_test_id("topic-sheet")
    expect(sheet.get_by_test_id("topic-map")).to_have_attribute("data-pack", f"atlas.{topic}")
    wait_settled(page)
    return sheet


@pytest.mark.parametrize("browser_name", ENGINES)
def test_knowledge_map_colours_route_and_keyboard(launch, origin, shots, browser_name):
    ctx, page, guard = app(launch(browser_name), origin, "plan/route")
    try:
        open_weekly(page, "map")
        total = len(pack("parabola")["tasks"])
        squares = page.locator("[data-testid=map-node][data-id=parabola] [data-category]")
        expect(squares).to_have_count(total)
        assisted = page.locator("[data-testid=map-node][data-id=parabola] [data-category=assisted]")
        expect(assisted).to_have_count(2)
        expect(page.locator("[data-testid=map-node][data-id=parabola] [data-category=unknown]")).to_have_count(total - 2)
        # Colours come from the category tokens; each category has its glyph and words too.
        border = assisted.first.evaluate("e => getComputedStyle(e).borderTopColor")
        assert border == colour(page, "--map-assisted") == colour(page, "--warning")
        expect(assisted.first.locator("svg")).to_have_count(1)
        assert assisted.first.get_attribute("aria-label") == "Move the vertex: Assisted"
        page.get_by_test_id("evidence-help").click()
        legend = page.get_by_test_id("map-legend")
        expect(legend.locator("li[data-category=assisted]")).to_contain_text("Assisted")
        expect(legend.locator("li[data-category=unknown]")).to_contain_text("No evidence")
        page.keyboard.press("Escape")
        page.screenshot(path=str(shots / f"map-{browser_name}.png"))
        assert run_axe(page) == []
        sheet = topic_map(page, "parabola")
        graph = sheet.get_by_test_id("task-graph")
        nodes = graph.locator("[data-testid=task-node]")
        expect(nodes).to_have_count(total)
        assert "Assisted" in graph.locator("[data-testid=task-node][data-category=assisted]").first.get_attribute("aria-label")
        # Layers come from the core: a task never sits above one it builds on.
        layers = {n.get_attribute("data-id"): int(n.get_attribute("data-layer")) for n in nodes.all()}
        for task in pack("parabola")["tasks"]:
            for r in task.get("requires", []):
                assert layers[task["id"]] > layers[r], (task["id"], r)
        assert run_axe(page) == []
        # Keyboard: one tab stop, arrows move between tasks, Enter shows the diagnosis.
        first = nodes.first
        first.focus()
        assert graph.locator("[data-testid=task-node][tabindex='0']").count() == 1
        page.keyboard.press("ArrowDown")
        focused = page.evaluate("document.activeElement.dataset.id")
        assert layers[focused] == 1, focused
        page.keyboard.press("Enter")
        expect(sheet.get_by_test_id("task-diagnosis").locator("h3")).to_have_text(
            page.evaluate("document.activeElement.querySelector('.label').textContent")
        )
        page.keyboard.press("Home")
        assert page.evaluate("document.activeElement.dataset.id") == first.get_attribute("data-id")
        assert run_axe(page) == []
        page.keyboard.press("Escape")
        expect(page.locator("dialog[open]")).to_have_count(0)
        # The route is the linear equivalent: the same facts in text.
        page.get_by_role("radiogroup", name="Plan view").get_by_role("radio", name="Route").click()
        rows = page.locator("[data-testid=route-stop][data-topic=parabola] [data-testid=route-task]")
        expect(rows).to_have_count(total)
        expect(rows.filter(has_text="Assisted")).to_have_count(2)
        expect(page.locator("[data-testid=route-stop][data-topic=parabola]")).to_contain_text("Builds on Slope of a line")
        assert run_axe(page) == []
        # The lab pack maps too.
        page.locator("[data-testid=other-maps] > summary").click()
        page.locator("[data-testid=other-map][data-pack='atlas.solids']").click()
        expect(page.get_by_test_id("topic-map")).to_have_attribute("data-pack", "atlas.solids")
        expect(page.locator("[data-testid=task-node]")).to_have_count(len(pack_lab()["tasks"]))
        assert run_axe(page) == []
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_knowledge_map_opens_from_the_lesson_header(launch, origin, browser_name):
    from answers import open_lesson

    ctx, page, guard = app(launch(browser_name), origin)
    try:
        open_lesson(page, origin, "slope")
        page.get_by_test_id("open-map").click()
        expect(page.get_by_test_id("topic-map")).to_have_attribute("data-pack", "atlas.slope")
        # Slope was solved on the first try in the seed.
        expect(page.locator("[data-testid=task-node][data-category=first_try]")).to_have_count(len(pack("slope")["tasks"]))
        # Closing leaves the learner on the map, with focus on the topic they came for.
        page.keyboard.press("Escape")
        expect(page.locator("dialog[open]")).to_have_count(0)
        wait_settled(page)
        assert page.evaluate("document.activeElement !== document.body"), "focus was lost"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- the map of topics


@pytest.mark.parametrize("browser_name", ENGINES)
def test_topic_map_states_links_and_the_remembered_view(launch, origin, shots, browser_name):
    ctx, page, guard = app(launch(browser_name), origin, "plan/route")
    try:
        open_weekly(page, "map")
        nodes = page.locator("[data-testid=map-node]:not(.outside)")
        expect(nodes).to_have_count(4)
        states = {n.get_attribute("data-id"): n.get_attribute("data-state") for n in nodes.all()}
        # Slope is solved; parabola builds on it and is under way; harmonic waits for sine.
        assert states == {"slope": "done", "parabola": "progress", "sine": "new", "harmonic": "after"}, states
        links = {(e.get_attribute("data-from"), e.get_attribute("data-to")) for e in page.locator("[data-testid=map-edge]").all()}
        assert links == {("slope", "parabola"), ("sine", "harmonic"), ("slope", "ohm"), ("powers-of-two", "binary-search")}, links
        page.screenshot(path=str(shots / f"topic-map-{browser_name}.png"))
        assert run_axe(page) == []
        page.get_by_role("radiogroup", name="Plan view").get_by_role("radio", name="Route").click()
        page.reload()
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        # The route is remembered; a reload comes back to it on the goal page (D-119).
        expect(page.get_by_test_id("route")).to_be_visible()
        open_weekly(page)
        page.get_by_role("radiogroup", name="Plan view").get_by_role("radio", name="Map").click()
        expect(page.get_by_test_id("route")).to_have_count(0)
        # Enter on a node opens its sheet, and Open topic there opens the lesson.
        page.locator("[data-testid=map-node][data-id=parabola]").focus()
        page.keyboard.press("Enter")
        page.get_by_test_id("topic-sheet").get_by_role("button", name="Open topic").click()
        expect(page.locator("h1[data-page-heading]")).to_have_text(TITLES["parabola"])
        wait_settled(page)
        assert page.evaluate("document.activeElement.matches('h1[data-page-heading]')"), "focus after Open topic"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_topic_map_keeps_browser_shortcuts_and_says_what_a_topic_waits_for(launch, origin, browser_name):
    """Ctrl+End on a node is the browser's, not a jump to the last topic; a topic that waits for
    another says so, and Enter on it does not start its lesson (review 04ui U11, U12)."""
    ctx, page, guard = app(launch(browser_name), origin, "plan/route")
    try:
        open_weekly(page, "map")
        nodes = page.locator("[data-testid=map-node]")
        expect(nodes).to_have_count(7)
        first = nodes.first
        first.focus()
        start = page.evaluate("document.activeElement.dataset.id")
        for combo in ("Control+End", "Control+Home", "Alt+ArrowRight", "Meta+End"):
            page.keyboard.press(combo)
            assert page.evaluate("document.activeElement.dataset.id") == start, combo
        page.keyboard.press("End")
        assert page.evaluate("document.activeElement.dataset.id") != start
        waiting = page.locator("[data-testid=map-node][data-state=after]:not(.outside)")
        expect(waiting).to_have_attribute("aria-label", "Harmonic motion, After Sine and the unit circle")
        route = page.get_attribute("[data-testid=shell]", "data-route")
        waiting.focus()
        page.keyboard.press("Enter")
        expect(page.get_by_test_id("topic-map")).to_have_attribute("data-pack", "atlas.harmonic")
        assert page.get_attribute("[data-testid=shell]", "data-route") == route
        wait_settled(page)
        assert run_axe(page) == []
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- mixed check


def mixed_item(page, right=True):
    exam = page.get_by_test_id("exam")
    exam.wait_for()
    topic = exam.get_attribute("data-item-topic")
    before = exam.locator("[role=progressbar]").get_attribute("aria-valuenow")
    answer_exam_item(page, topic, right)
    page.wait_for_function(
        """b => !!document.querySelector('#recap-heading') ||
          document.querySelector('[data-testid=exam] [role=progressbar]')?.getAttribute('aria-valuenow') !== b""",
        arg=before,
    )
    return topic


@pytest.mark.parametrize("browser_name", ENGINES)
def test_mixed_check_with_resume_and_discard(launch, origin, shots, browser_name):
    ctx, page, guard = app(launch(browser_name), origin, "practice/training")
    try:
        page.get_by_role("button", name=re.compile("^Mixed check")).click()
        exam = page.get_by_test_id("exam")
        expect(exam).to_have_attribute("data-kind", "mixed")
        # Exam rules: no hint, no verdict while it runs; the evidence controls are there.
        assert page.locator("[data-testid=hint-button]").count() == 0
        expect(page.get_by_test_id("exam-topic")).to_contain_text("Mixed check · ")
        total = int(exam.locator("[role=progressbar]").get_attribute("aria-valuemax"))
        assert total == 8, total
        set_evidence(page, 3, None, "[data-testid=exam]")
        assert run_axe(page) == []
        seen = {mixed_item(page)}
        assert page.locator("[data-testid=feedback-correct], [data-testid=feedback-wrong], [data-testid=repair]").count() == 0
        # Leave, restart the app, resume where it was.
        page.get_by_role("button", name="Exit").click()
        page.reload()
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        paused = page.get_by_test_id("paused-attempt")
        expect(paused).to_contain_text("Mixed check")
        expect(paused).to_contain_text(f"2 of {total}")
        paused.get_by_role("button", name="Resume").click()
        expect(page.get_by_test_id("exam").locator("[role=progressbar]")).to_have_attribute("aria-valuenow", "1")
        for _ in range(total - 1):
            seen.add(mixed_item(page, right=len(seen) % 3 != 0))
        assert len(seen) >= 2, seen
        page.locator("#recap-heading").wait_for()
        # Explanations only now, with each item's own topic.
        wheres = page.locator("[data-testid=recap-item] .where").all_inner_texts()
        assert len({w.split(" · ")[1] for w in wheres}) >= 2, wheres
        page.screenshot(path=str(shots / f"mixed-recap-{browser_name}.png"))
        assert run_axe(page) == []
        # A second one, discarded.
        page.goto(f"{origin}/?route=practice/training")
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        page.get_by_role("button", name=re.compile("^Mixed check")).click()
        page.get_by_test_id("exam").wait_for()
        page.get_by_role("button", name="Exit").click()
        page.get_by_test_id("paused-attempt").get_by_role("button", name="Discard").click()
        page.get_by_role("dialog").get_by_role("button", name="Discard").click()
        expect(page.get_by_test_id("paused-attempt")).to_have_count(0)
        page.reload()
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        expect(page.get_by_test_id("paused-attempt")).to_have_count(0)
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- lab


@pytest.mark.parametrize("browser_name", ENGINES)
def test_lab_prediction_is_graded_by_the_core(launch, origin, shots, browser_name):
    task = next(x for x in pack_lab()["tasks"] if x["id"] == "predict-cone")
    repair = task["misconceptions"][0]["repair"]
    ctx, page, guard = app(launch(browser_name), origin, "lab/solids")
    try:
        expect(page.get_by_test_id("prediction-prompt")).to_have_text(task["prompt"])
        feedback = page.get_by_test_id("prediction-feedback")
        page.get_by_role("button", name="It halves").click()
        expect(feedback).to_contain_text("Not quite.")
        expect(feedback).to_contain_text(repair)
        page.get_by_role("button", name="It falls to one third").click()
        expect(feedback).to_contain_text("Correct.")
        data = store(page)
        session = data["sessions"]["s-solids.predict-cone.guided"]
        assert session["pack_id"] == "atlas.solids"
        receipts = [m["attachment"] for m in data["messages"] if m["attachment"] and m["attachment"].get("session_id") == "s-solids.predict-cone.guided"]
        assert [r["correct"] for r in receipts] == [False, True]
        assert receipts[0]["misconception"]["tag"] == "cone-half-cylinder"
        # New numbers, a new prediction: the next round is a fresh session of the same task.
        page.get_by_role("slider", name="Height", exact=True).focus()
        page.keyboard.press("ArrowRight")
        expect(feedback).to_have_text("The numbers changed. Choose an answer again to compare.")
        page.get_by_role("button", name="It falls to one third").click()
        expect(feedback).to_contain_text("Correct.")
        assert "s-solids.predict-cone.guided-2" in store(page)["sessions"]
        page.screenshot(path=str(shots / f"lab-{browser_name}.png"))
        assert run_axe(page) == []
        guard.check()
    finally:
        ctx.close()


def pack_lab() -> dict:
    return json.loads((ROOT / "packs" / "lab" / "solids.json").read_text())


# ---------------------------------------------------------------- layouts


VIEWS = {
    "review": ("practice/review", 60.0, "[data-testid=review-item]"),
    "map": ("plan/map", 0.0, "[data-testid=map-node]"),
    "topic-sheet": ("plan/route", 0.0, "[data-testid=task-node]"),
    "route": ("plan/route", 0.0, "[data-testid=route-stop]"),
    "calibration": ("plan/confidence", 0.0, "[data-testid=calibration-bar], #main [data-testid=empty]"),
    "mixed": ("practice/training", 0.0, "[data-testid=exam]"),
    "lab": ("lab/solids", 0.0, "[data-testid=prediction-choices] button"),
}


@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("size", [(1440, 900), (393, 873), (640, 360)], ids=["1440", "393", "640x360"])
@pytest.mark.parametrize("browser_name", per_browser("chromium"))
def test_new_views_fit_every_viewport(launch, origin, shots, browser_name, size, theme):
    """Every new view at 1440, 393 and 640×360, dark and light: nothing sticks out sideways."""
    from support import horizontal_overflow

    browser = launch(browser_name)
    for name, (route, hours, ready) in VIEWS.items():
        ctx, page, guard = app(browser, origin, route, hours=hours, viewport=size, theme=theme, touch=size[0] < 800)
        try:
            if name == "review":
                begin(page)
            if name == "topic-sheet":
                open_weekly(page, "map")
                page.locator("[data-testid=map-node][data-id=parabola]").click()
                page.locator("[data-testid=task-node]").first.wait_for()
            if name == "mixed":
                page.get_by_role("button", name=re.compile("^Mixed check")).click()
            page.locator(ready).first.wait_for(timeout=15000)
            wait_settled(page)
            assert horizontal_overflow(page) == [], (name, size, theme)
            page.screenshot(path=str(shots / f"layout-{name}-{size[0]}x{size[1]}-{theme}.png"))
            guard.check()
        finally:
            ctx.close()

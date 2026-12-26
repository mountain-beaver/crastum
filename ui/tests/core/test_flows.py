"""Exam with resume, plan apply and undo, notes, restore and the expression detail, through
the real controls of the web build (core in WASM, data in the browser store)."""

from __future__ import annotations

import json

import pytest

from answers import reload, enter, open_lesson, pack, per_browser, right_value, set_scene
from support import BROWSERS, goto, open_app, shot, wait_settled

ALL = per_browser(*BROWSERS)


START_PLAN = "How a neural network learns · 4 days a week, 30 min"


def plan_line(page):
    """The goal and the pace as the plan's strip says them."""
    goal = page.get_by_test_id("plan-goal").inner_text()
    pace = page.get_by_test_id("plan-pace").locator("span").first.inner_text()
    return " ".join(f"{goal} · {pace}".split())


def answer_item(page, topic):
    """Answers the exam item on screen with the right answer of the pack task it shows."""
    prompt = page.locator("#exam-question").inner_text()
    task = next(x for x in pack(topic)["tasks"] if x["prompt"] == prompt)
    a = task["answer"]
    if a["kind"] == "scene":
        set_scene(page, topic, a["goal"])
        page.locator("[data-testid=exam-next]").click()
    elif a["kind"] in ("choice", "boolean"):
        key = a["correct"] if a["kind"] == "choice" else str(a["value"]).lower()
        page.locator(f"[data-testid=choice][data-key='{key}']").click()
        page.locator("[data-testid=exam-next]").click()
    else:
        enter(page, topic, a, right_value(a), check="[data-testid=exam-next]")


def exam_position(page):
    return page.locator("[role=progressbar]").get_attribute("aria-valuenow")


@pytest.mark.parametrize("browser_name", ALL)
def test_exam_resume_after_reload(launch, origin, shots, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, route="practice/training")
    try:
        page.get_by_role("button", name="Exam", exact=False).first.click()
        page.locator("[data-testid=exam]").wait_for()
        assert page.locator("[data-testid=exam]").get_attribute("data-kind") == "exam"
        topic = "slope"  # the current week of the starting plan
        total = len(pack(topic)["tasks"])
        # No help of any kind while the exam is open: no hint, no repair, no verdict.
        for _ in range(2):
            assert page.locator("[data-testid=hint-button]").count() == 0
            assert page.locator("[data-testid=repair], [data-testid=feedback-wrong], [data-testid=feedback-correct]").count() == 0
            before = exam_position(page)
            answer_item(page, topic)
            page.wait_for_function("b => document.querySelector('[role=progressbar]').getAttribute('aria-valuenow') !== b", arg=before)
        assert exam_position(page) == "2"
        if browser_name == "chromium":
            shot(page, shots / "after/exam-1440.png", guard)

        # Leave, reload (a restart of the web demo): the exam is offered again where it stopped.
        page.get_by_role("button", name="Exit").click()
        reload(page)
        goto(page, origin, "practice/training")
        page.get_by_role("button", name="Resume").click()
        page.locator("[data-testid=exam]").wait_for()
        assert exam_position(page) == "2"
        for _ in range(total - 2):
            before = exam_position(page)
            answer_item(page, topic)
            if page.locator("#recap-heading").count():
                break
            page.wait_for_function(
                "b => !document.querySelector('[role=progressbar]') || document.querySelector('[role=progressbar]').getAttribute('aria-valuenow') !== b",
                arg=before,
            )
        heading = page.locator("#recap-heading")
        heading.wait_for()
        assert heading.inner_text() == f"{total} of {total} correct"
        assert page.locator("[data-testid=recap-item]").count() == total
        guard.check(browser_name)
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_exam_discard_is_not_offered_again(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, route="practice/training")
    try:
        page.get_by_role("button", name="Exam", exact=False).first.click()
        page.locator("[data-testid=exam]").wait_for()
        page.get_by_role("button", name="Exit").click()
        page.get_by_role("button", name="Discard").first.click()
        page.get_by_role("dialog").get_by_role("button", name="Discard").click()
        page.wait_for_function("() => !document.body.innerText.includes('Resume')")
        reload(page)
        goto(page, origin, "practice/training")
        wait_settled(page)
        assert page.get_by_role("button", name="Resume").count() == 0
        guard.check(browser_name)
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_plan_apply_and_undo_persist(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, route="plan/route")
    try:
        assert plan_line(page) == START_PLAN
        page.get_by_role("button", name="Edit plan").click()
        sheet = page.locator("dialog[open]")
        sheet.get_by_role("button", name="Algorithms and growth", exact=True).click()
        sheet.get_by_role("button", name="Preview plan").click()
        sheet.get_by_role("button", name="Apply plan").click()
        sheet.wait_for(state="hidden")
        page.wait_for_function("() => document.querySelector('[data-testid=plan-goal]').innerText.startsWith('Algorithms')")
        reload(page)
        goto(page, origin, "plan/route")
        assert plan_line(page).startswith("Algorithms and growth"), "the applied plan is stored"
        page.get_by_role("button", name="Undo plan change").click()
        page.wait_for_function("() => document.querySelector('[data-testid=plan-goal]').innerText.startsWith('How a neural')")
        reload(page)
        goto(page, origin, "plan/route")
        assert plan_line(page) == START_PLAN, "the undo is stored"
        assert page.get_by_role("button", name="Undo plan change").count() == 0
        guard.check(browser_name)
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_notes_and_draft_survive_reload(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, route="lesson&thread=t-ohm")
    try:
        open_lesson(page, origin, "ohm")
        page.locator("[data-testid=open-notes]").click()
        notes = page.locator("[data-testid=notes-input]")
        notes.fill("U = I R, so I = U / R.")
        page.locator("[data-testid=notes-close]").click()
        page.wait_for_function("() => document.querySelector('[data-testid=open-notes]')?.getAttribute('aria-expanded') === 'false'")
        page.locator("[data-testid=composer-input]").fill("Why is the line straight?")
        page.wait_for_timeout(700)
        reload(page)
        open_lesson(page, origin, "ohm")
        assert page.locator("[data-testid=composer-input]").input_value() == "Why is the line straight?"
        page.locator("[data-testid=open-notes]").click()
        assert page.locator("[data-testid=notes-input]").input_value() == "U = I R, so I = U / R."
        page.locator("[data-testid=notes-close]").click()
        goto(page, origin, "library/notes")
        assert "U = I R, so I = U / R." in page.locator("[data-testid=notes-list]").inner_text()
        guard.check(browser_name)
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_expression_error_says_where(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, route="lesson&thread=t-parabola")
    try:
        open_lesson(page, origin, "parabola")
        tasks = pack("parabola")["tasks"]
        for i, task in enumerate(tasks[:-1]):
            enter(page, "parabola", task["answer"], right_value(task["answer"]))
            page.locator("[data-testid=feedback-correct]").wait_for()
            page.locator("[data-testid=next-task]").click()
            page.wait_for_function("id => document.querySelector('[data-testid=question]').dataset.task === id", arg=tasks[i + 1]["id"])
        field = page.locator("[data-testid=answer-input]")
        field.fill("(x - 2)^2 -")
        field.press("Enter")
        err = page.locator("[data-testid=answer-error]")
        err.wait_for()
        assert "could not be read" in err.inner_text() and "character 12" in err.inner_text(), err.inner_text()
        assert field.get_attribute("aria-invalid") == "true"
        field.fill("(x - 2)^2 - y")
        field.press("Enter")
        page.wait_for_function("() => document.querySelector('[data-testid=answer-error]')?.innerText.includes('“y”')")
        # Neither counts as an attempt: nothing was graded.
        page.locator("[data-testid=open-attempts]").click()
        assert page.get_by_text("No answers yet").count() == 1
        guard.check(browser_name)
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_restore_preview_merge_and_replace(launch, origin, tmp_path, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, route="lesson&thread=t-sine")
    try:
        open_lesson(page, origin, "sine")
        task = pack("sine")["tasks"][0]
        enter(page, "sine", task["answer"], right_value(task["answer"]))
        page.locator("[data-testid=feedback-correct]").wait_for()
        goto(page, origin, "settings/data")
        with page.expect_download() as dl:
            page.locator("[data-testid=backup-export]").click()
        backup = tmp_path / "atlas-backup.json"
        dl.value.save_as(backup)
        data = json.loads(backup.read_text())
        assert data["format"] == "atlas-web-backup" and data["data"]["threads"], "the backup holds the store"

        # A second, empty browser: restore with a preview, then Replace.
        ctx2, page2, guard2 = open_app(launch(browser_name), origin, route="settings/data")
        try:
            page2.locator("[data-testid=backup-file]").set_input_files(str(backup))
            preview = page2.locator("[data-testid=restore-preview]")
            preview.wait_for()
            assert "Answers 0" in page2.locator("[data-testid=preview-current]").inner_text()
            assert "Answers 1" in page2.locator("[data-testid=preview-incoming]").inner_text()
            page2.locator("[data-testid=restore-replace]").click()
            page2.wait_for_function("() => document.querySelector('[data-testid=data-message]').innerText.includes('restored')")
            reload(page2)
            open_lesson(page2, origin, "sine")
            # The restored answer solved the first task, so the lesson opens on the second.
            assert page2.locator("[data-testid=question]").get_attribute("data-task") == pack("sine")["tasks"][1]["id"]

            # Keep changes nothing; a bad file is refused with a message.
            goto(page2, origin, "settings/data")
            page2.locator("[data-testid=backup-file]").set_input_files(str(backup))
            page2.locator("[data-testid=restore-keep]").click()
            page2.wait_for_function("() => document.querySelector('[data-testid=data-message]').innerText.includes('Kept')")
            bad = tmp_path / "bad.json"
            bad.write_text('{"format":"atlas-web-backup","version":99,"data":{}}')
            page2.locator("[data-testid=backup-file]").set_input_files(str(bad))
            page2.wait_for_function("() => document.querySelector('[data-testid=data-message]').innerText.includes('newer')")
            guard2.check(browser_name + " restore")
        finally:
            ctx2.close()
        guard.check(browser_name)
    finally:
        ctx.close()


RECEIPTS = "JSON.parse(localStorage.getItem('atlas.store') || '{\"messages\":[]}').messages.filter(m => m.attempt_id)"


@pytest.mark.parametrize("browser_name", ALL)
def test_double_click_and_retry_record_one_attempt(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, route="lesson&thread=t-slope")
    guard.console = False  # the refused write below is logged by some engines
    try:
        open_lesson(page, origin, "slope")
        assert page.locator("[data-testid=question]").get_attribute("data-task") == "rise-over-run"
        page.locator("[data-testid=answer-input]").fill("2")
        page.locator("[data-testid=check]").dblclick()
        page.locator("[data-testid=feedback-correct]").wait_for()
        page.wait_for_timeout(300)
        assert page.evaluate(f"{RECEIPTS}.length") == 1, "a double click records one attempt"

        # The next task: the browser store refuses one write, the learner presses Check again.
        page.locator("[data-testid=next-task]").click()
        page.wait_for_function("() => document.querySelector('[data-testid=question]').dataset.task === 'set-line'")
        page.evaluate(
            """() => { const real = Storage.prototype.setItem; let once = true;
              Storage.prototype.setItem = function (k, v) {
                if (once && k === 'atlas.store' && v.split('"attempt_id":"a-').length > 3) {  // 2 per attempt: id and receipt
                  once = false; throw new DOMException('full', 'QuotaExceededError') }
                return real.call(this, k, v) } }"""
        )
        page.locator("[data-testid=check]").click()
        err = page.locator("[data-testid=answer-error]")
        err.wait_for()
        assert "no room left to save" in err.inner_text(), err.inner_text()
        assert page.evaluate(f"{RECEIPTS}.length") == 1
        page.locator("[data-testid=check]").click()
        page.locator("[data-testid=feedback-wrong], [data-testid=feedback-correct]").first.wait_for()
        events = page.evaluate(f"{RECEIPTS}.map(m => m.attachment.client_event)")
        assert len(events) == 2 and len(set(events)) == 2, events
        guard.check(browser_name)
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_double_click_on_a_wrong_answer_records_one_attempt(launch, origin, browser_name):
    # Acceptance 02-3: after a wrong verdict Check stays enabled; the same unchanged answer
    # is not graded again, a changed answer is a new attempt.
    ctx, page, guard = open_app(launch(browser_name), origin, route="lesson&thread=t-slope")
    try:
        open_lesson(page, origin, "slope")
        page.locator("[data-testid=answer-input]").fill("3")
        page.locator("[data-testid=check]").dblclick()
        page.locator("[data-testid=feedback-wrong]").wait_for()
        page.wait_for_timeout(300)
        assert page.evaluate(f"{RECEIPTS}.length") == 1, "a double click on a wrong answer records one attempt"
        page.locator("[data-testid=check]").click()
        page.get_by_text("Already checked. Revise your answer to try again.").wait_for()
        page.wait_for_timeout(300)
        assert page.evaluate(f"{RECEIPTS}.length") == 1, "the same unchanged answer is not graded again"
        page.locator("[data-testid=answer-input]").fill("5")
        page.locator("[data-testid=check]").click()
        page.wait_for_function(f"() => {RECEIPTS}.length === 2")
        guard.check(browser_name)
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_own_topic_survives_reload(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, route="start")
    try:
        page.locator("[data-testid=start-input]").fill("Motion pictures")
        page.keyboard.press("Enter")
        page.locator("[data-testid=own-topic]").wait_for()
        page.wait_for_function("() => (localStorage.getItem('atlas.store') || '').includes('Motion pictures')")
        reload(page)
        goto(page, origin, "start")
        sidebar = page.locator("[data-testid=sidebar]")
        sidebar.get_by_role("heading", name="My topics").wait_for()
        sidebar.locator("[data-testid=topic-open]", has_text="Motion pictures").click()
        page.locator("[data-testid=own-topic]").wait_for()
        assert page.locator("#main h1[data-page-heading]").inner_text() == "Motion pictures"
        guard.check(browser_name)
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_enter_on_the_scene_slider_checks_a_scene_task(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, route="lesson&thread=t-sine")
    try:
        open_lesson(page, origin, "sine")
        assert page.locator("[data-testid=question]").get_attribute("data-task") == "highest-point"
        slider = page.locator("[data-testid=scene-slider]")
        slider.focus()
        page.keyboard.press("Home")
        for _ in range(90):
            page.keyboard.press("ArrowRight")
        page.keyboard.press("Enter")
        page.locator("[data-testid=feedback-correct]").wait_for()
        # Solved: Enter on the slider no longer sends anything.
        slider.focus()
        page.keyboard.press("Enter")
        page.wait_for_timeout(300)
        assert page.evaluate(f"{RECEIPTS}.length") == 1
        guard.check(browser_name)
    finally:
        ctx.close()

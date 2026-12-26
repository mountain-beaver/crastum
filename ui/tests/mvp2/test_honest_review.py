"""Stage 4 (D-135): a check and a typed answer survive a restart in the middle, "I don't know" in the
check and in Review, options after the answer in the head, a task taken out and put back, and a message
that waits for the end of a reply. The same data on a real host, with the fixture model."""

from __future__ import annotations

import json

import pytest
from mvp2_support import ALL, T, connect_model, goto, open_desktop, restart, settle, shot, wait_done
from support import begin_review
from test_ask import open_from_sidebar, start_topic
from test_check_to_review import DAY_MS, open_review, produced_task

QUESTION = "How do I add one quarter and one half?"
POINTS = ["Only parts of one size can be counted together.", "One half is two quarters."]


def choice_task() -> dict:
    """A question that can be answered in the head: its options come after a click."""
    return {
        "kind": "core",
        "id": "half-in-quarters",
        "title": "A half in quarters",
        "prompt": "How many quarters are in one half?",
        "hint": "Cut the half once more.",
        "answer": {
            "kind": "choice",
            "options": [{"key": "a", "text": "Two"}, {"key": "b", "text": "Four"}, {"key": "c", "text": "One"}],
            "correct": "a",
        },
    }


def new_task() -> dict:
    """Another question than those of the first check: a repeated one is refused."""
    return {
        "kind": "core",
        "id": "eighths",
        "title": "Eighths",
        "prompt": "Write three eighths as a decimal number.",
        "hint": "Divide the top by the bottom.",
        "answer": {"kind": "numeric", "value": 0.375, "calc": "3/8"},
    }


def check(page):
    return page.locator("[data-testid=micro-check]")


def looks(page, run_dir, name: str):
    """The screen at both widths, dark and light."""
    for width, height in ((1440, 900), (393, 852)):
        page.set_viewport_size({"width": width, "height": height})
        for theme in ("dark", "light"):
            page.evaluate("t => { document.documentElement.dataset.theme = t }", theme)
            page.wait_for_timeout(300)  # the colours change with a transition
            shot(page, run_dir, f"{name}-{width}-{theme}")
        wide = page.evaluate("document.documentElement.scrollWidth - innerWidth")
        assert wide <= 0, f"{name}: the page is {wide} px too wide at {width}"
    page.evaluate("document.documentElement.dataset.theme = 'dark'")
    page.set_viewport_size({"width": 1440, "height": 900})


def topic_with_check(page, model) -> str:
    connect_model(page, model)
    model.script({"text": "Make the denominators match first.", "chunks": 3})
    thread = start_topic(page, QUESTION)
    wait_done(page)
    tasks = [choice_task(), produced_task()]
    takeaways = [{"text": POINTS[0], "tasks": []}, {"text": POINTS[1], "tasks": [1]}]
    model.script({"text": json.dumps({"title": "Fractions", "locale": "en", "tasks": tasks, "takeaways": takeaways}), "chunks": 4})
    page.locator("[data-testid=message-check]").click()
    page.locator("[data-testid=micro-check][data-phase=open]").wait_for(timeout=T)
    return thread


@pytest.mark.parametrize("browser_name", ALL)
def test_a_check_survives_a_restart_and_is_honest_about_what_is_not_known(
    launch, host, host_factory, open_model, run_dir, browser_name
):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    thread = topic_with_check(page, model)
    # The options come after the answer in the head; a digit chooses nothing before that.
    gate = check(page).locator("[data-testid=options-open]")
    gate.wait_for(timeout=T)
    if browser_name == "chromium":
        looks(page, run_dir, "check-closed")
    gate.focus()
    page.keyboard.press("1")
    assert check(page).locator("[data-testid=choice]").count() == 0
    page.keyboard.press("Enter")
    assert check(page).locator("[data-testid=choice]").count() == 3
    assert page.evaluate("document.activeElement.dataset.testid") == "choice"

    check(page).locator("[data-testid=check-unknown]").dblclick()
    check(page).locator("[data-testid=check-next]").wait_for(timeout=T)
    if browser_name == "chromium":
        looks(page, run_dir, "check-unknown")
    page.wait_for_timeout(700)
    check(page).locator("[data-testid=check-next]").click()
    check(page).locator("input").first.fill("0.7")
    settle(page)
    page.wait_for_timeout(600)

    # The window closes in the middle of the second task.
    host = restart(ctx, host, host_factory)
    ctx, page, guard = open_desktop(launch(browser_name), host, route="start")
    open_from_sidebar(page, thread)
    field = check(page).locator("input").first
    field.wait_for(timeout=T)
    assert field.input_value() == "0.7"
    field.fill("0.75")
    check(page).locator("[data-testid=check-submit]").click()
    check(page).locator("[data-testid=check-result][data-verdict=correct]").wait_for(timeout=T)
    check(page).locator("[data-testid=check-next]").click()
    page.locator("[data-testid=check-next-starts]").wait_for(timeout=T)
    if browser_name == "chromium":
        looks(page, run_dir, "check-summary")
    settle(page)
    guard.check("a check over a restart")

    # The next check is told the one point that no task proved.
    model.script({"text": json.dumps({"title": "Fractions", "locale": "en", "tasks": [new_task()]}), "chunks": 4})
    page.locator("[data-testid=message-check]").first.click()
    page.locator("[data-testid=micro-check][data-phase=open]").wait_for(timeout=T)
    asked = json.loads(model.asked()[-1]["user"])
    assert asked.get("request", asked)["unchecked_points"] == [POINTS[0]]
    settle(page)

    # The next day only what was not known is back.
    host = restart(ctx, host, lambda: host_factory(days_later=1))
    ctx, page, guard = open_desktop(launch(browser_name), host, route="start")
    page.clock.set_system_time(page.evaluate("Date.now()") / 1000 + DAY_MS / 1000)
    open_review(page)
    begin_review(page, 1, T)
    item = page.locator("[data-testid=review-item]")
    assert item.get_attribute("data-task") == "half-in-quarters"
    if browser_name == "chromium":
        looks(page, run_dir, "review-closed")
    page.locator("[data-testid=review-unknown]").dblclick()
    page.locator("[data-testid=review-right]").wait_for(timeout=T)
    assert "Two" in page.locator("[data-testid=review-right]").inner_text()
    assert page.locator("[data-testid=review-repair]").count() == 0
    if browser_name == "chromium":
        looks(page, run_dir, "review-unknown")
    guard.check("I don't know in Review")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_a_task_is_taken_out_and_put_back(launch, host, host_factory, open_model, run_dir, browser_name):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    topic_with_check(page, model)
    check(page).locator("[data-testid=check-unknown]").click()
    check(page).locator("[data-testid=check-next]").wait_for(timeout=T)
    settle(page)
    host = restart(ctx, host, lambda: host_factory(days_later=1))
    ctx, page, guard = open_desktop(launch(browser_name), host, route="start")
    page.clock.set_system_time(page.evaluate("Date.now()") / 1000 + DAY_MS / 1000)
    open_review(page)
    begin_review(page, 1, T)
    menu = page.locator("[data-testid=task-menu]")
    menu.click()
    page.locator("[data-testid=task-wrong]").click()
    page.locator("[data-testid=task-reason-answer]").wait_for(timeout=T)
    if browser_name == "chromium":
        page.wait_for_timeout(300)
        shot(page, run_dir, "withdraw-why")
    page.keyboard.press("Escape")
    assert page.evaluate("document.activeElement.dataset.testid") == "task-menu"
    menu.click()
    page.locator("[data-testid=task-wrong]").click()
    page.locator("[data-testid=task-reason-answer]").click()
    page.locator("[data-testid=review-finished]").wait_for(timeout=T)
    assert page.locator("[data-testid=review-item]").count() == 0
    if browser_name == "chromium":
        shot(page, run_dir, "withdrawn")
    # The task is on screen again at once, without opening the review anew.
    page.get_by_role("button", name="Put back").click()
    page.locator("[data-testid=review-item][data-task=half-in-quarters]").wait_for(timeout=T)
    settle(page)
    guard.check("a task taken out and put back")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_what_keeps_slipping_is_talked_over_and_a_task_comes_back_from_its_place(
    launch, host, host_factory, open_model, run_dir, browser_name
):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    thread = topic_with_check(page, model)
    check(page).locator("[data-testid=check-unknown]").click()
    check(page).locator("[data-testid=check-next]").wait_for(timeout=T)

    def on_day(ctx, host, days: int):
        """The review of what is due that many days later, on the same data."""
        host = restart(ctx, host, lambda: host_factory(days_later=days))
        ctx, page, guard = open_desktop(launch(browser_name), host, route="start")
        page.clock.set_system_time(page.evaluate("Date.now()") / 1000 + days * DAY_MS / 1000)
        settle(page)  # WebKit reports a request cut off by the reload as an error of the page
        page.reload()
        open_review(page)
        begin_review(page, 1, T)
        return host, ctx, page, guard

    # Missed on the first day and on three days after it: the skill keeps slipping.
    for days in (1, 2, 3):
        host, ctx, page, guard = on_day(ctx, host, days)
        page.locator("[data-testid=review-unknown]").click()
        page.locator("[data-testid=review-right]").wait_for(timeout=T)
        settle(page)

    goto(page, "subject/other")
    page.locator("[data-testid=place-page]").wait_for(timeout=T)
    page.locator("[data-testid=skills-filter]").get_by_role("radio", name="Not holding").click()
    row = page.locator("[data-testid=place-skill]")
    assert row.count() == 1
    if browser_name == "chromium":
        looks(page, run_dir, "not-holding")
    # The topic opens with the skill quoted in the composer; nothing is sent by itself.
    row.locator("[data-testid=skill-discuss]").click()
    page.locator("[data-testid=composer-attachment]", has_text="A half in quarters").wait_for(timeout=T)
    assert page.locator(f"[data-thread='{thread}']").count() > 0 or thread in page.url
    assert page.locator("[data-testid=sent-message]").count() == 1
    if browser_name == "chromium":
        looks(page, run_dir, "discuss")

    # The next day the task is taken out in Review; it comes back from the page of its subject.
    host, ctx, page, guard = on_day(ctx, host, 4)
    page.locator("[data-testid=task-menu]").click()
    page.locator("[data-testid=task-wrong]").click()
    page.locator("[data-testid=task-reason-answer]").click()
    page.locator("[data-testid=review-finished]").wait_for(timeout=T)
    goto(page, "subject/other")
    fold = page.locator("[data-testid=withdrawn]")
    fold.locator("summary").click()
    assert fold.locator("[data-testid=withdrawn-row]").count() == 1
    assert "How many quarters are in one half?" in fold.inner_text()
    if browser_name == "chromium":
        page.wait_for_timeout(300)
        looks(page, run_dir, "withdrawn-list")
    fold.locator("[data-testid=withdrawn-restore]").click()
    fold.wait_for(state="detached", timeout=T)
    page.locator("[data-testid=place-skill]").wait_for(timeout=T)
    guard.check("a skill that keeps slipping and the way back of a task")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_a_message_waits_for_the_end_of_a_reply(launch, host, open_model, run_dir, browser_name):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    connect_model(page, model)
    slow = {"text": "Make the denominators match first. " * 6, "chunks": 12, "delay_ms": 250}
    model.script(slow, {"text": "Then add the numerators.", "chunks": 3}, slow)
    start_topic(page, QUESTION)
    field = page.locator("[data-testid=composer-input]")
    field.fill("And after that?")
    page.keyboard.press("Enter")
    queued = page.locator("[data-testid=queued]")
    queued.wait_for(timeout=T)
    field.fill("With an example.")
    page.keyboard.press("Enter")
    assert "And after that?\n\nWith an example." in queued.inner_text()
    if browser_name == "chromium":
        looks(page, run_dir, "queued")
    wait_done(page, count=2)
    assert queued.count() == 0
    sent = page.locator("[data-testid=sent-message]")
    assert sent.count() == 2

    # Stop gives the words back and sends nothing.
    # A reply is shown as done a moment before the next message may go: until then it would wait too.
    page.locator("[data-testid=composer-send]").wait_for(timeout=T)
    field.fill("One more thing")
    page.keyboard.press("Enter")
    field.fill("Not this one")
    page.keyboard.press("Enter")
    queued.wait_for(timeout=T)
    page.locator("[data-testid=composer-stop]").click()
    page.wait_for_function("() => document.querySelector('[data-testid=composer-input]').value === 'Not this one'", timeout=T)
    page.wait_for_timeout(500)
    assert sent.count() == 3 and queued.count() == 0
    guard.check("a message that waits")
    ctx.close()

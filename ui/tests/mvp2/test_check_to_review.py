"""Delight test, check 4: in a topic of their own the learner checks their understanding, sees
honest grading and finds the result in Review (docs/mvp-v2/PRODUCT_SPEC.md, section 7)."""

from __future__ import annotations

import json

import pytest
from mvp2_support import ALL, T, connect_model, open_desktop, restart, settle, shot, wait_done
from support import begin_review, open_options
from test_ask import open_from_sidebar, start_topic

QUESTION = "How do I add one quarter and one half?"
DAY_MS = 86_400_000


def picked_task() -> dict:
    """A choice: solved after a wrong pick, it earns no level and comes back the next day (D-113)."""
    return {
        "kind": "core",
        "id": "same-size",
        "title": "Parts of one size",
        "prompt": "Which parts can be counted together?",
        "hint": "Think about the size of each part.",
        "answer": {
            "kind": "choice",
            "options": [{"key": "a", "text": "Parts of one size"}, {"key": "b", "text": "Any two parts"}],
            "correct": "a",
        },
    }


def produced_task() -> dict:
    """A number typed by the learner: solved at once, it holds and comes back later."""
    return {
        "kind": "core",
        "id": "quarter-plus-half",
        "title": "A sum of fractions",
        "prompt": "What is one quarter plus one half, as a decimal?",
        "hint": "Write the half in quarters.",
        "answer": {"kind": "numeric", "value": 0.75, "calc": "1/4+1/2"},
    }


def check(page):
    return page.locator("[data-testid=micro-check]")


def answer(page, verdict: str):
    """The learner presses Check and reads the verdict of the core."""
    page.locator("[data-testid=check-submit]").click()
    check(page).locator(f"[data-testid=check-result][data-verdict={verdict}]").wait_for(timeout=T)


def pick(page, key: str, verdict: str):
    open_options(check(page))
    check(page).locator(f"[data-testid=choice][data-key={key}]").click()
    answer(page, verdict)


def open_review(page):
    """The learner opens Review from the sidebar."""
    page.locator("[data-testid=nav-practice]").click()
    page.wait_for_function(
        "() => document.querySelector('[data-testid=shell]')?.dataset.route === 'practice/review'", timeout=T
    )
    page.locator("[data-testid=review-start], [data-testid=review-finished]").first.wait_for(timeout=T)


@pytest.mark.parametrize("browser_name", ALL)
def test_a_check_in_an_own_topic_is_graded_and_comes_back_in_review(
    launch, host, host_factory, open_model, run_dir, browser_name
):
    """The learner solves one task after a wrong pick and one at once, then meets the missed one in
    Review the next day and both a month later (D-113)."""
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    connect_model(page, model)
    model.script({"text": "Make the denominators match first.", "chunks": 3})
    thread = start_topic(page, QUESTION)
    wait_done(page)

    practice = {"title": "Fractions", "locale": "en", "tasks": [picked_task(), produced_task()]}
    model.script({"text": json.dumps(practice), "chunks": 4})
    page.locator("[data-testid=message-check]").click()
    page.locator("[data-testid=micro-check][data-phase=open]").wait_for(timeout=T)
    pick(page, "b", "wrong")
    assert page.locator("[data-testid=check-next]").count() == 0
    shot(page, run_dir, f"check-wrong-{browser_name}")
    pick(page, "a", "correct")
    page.locator("[data-testid=check-next]").click()
    check(page).locator("input").first.fill("0.75")
    answer(page, "correct")
    shot(page, run_dir, f"check-right-{browser_name}")
    page.locator("[data-testid=check-next]").click()

    summary = page.locator("[data-testid=check-summary]")
    summary.wait_for(timeout=T)
    lines = [line.strip() for line in summary.inner_text().splitlines() if line.strip()]
    assert lines == [
        "1 of 2 solved independently",
        "1 solved on a later try",
        "1 holds: it comes back later",
        "1 comes back tomorrow",
    ], lines
    assert page.locator("[data-testid=check-review]").inner_text().strip() == "2 added to Review"
    assert len(model.asked()) == 2, "the chat reply and the tasks, no grading by the model"
    assert len(model.labels()) == 1, "the topic was named once"
    shot(page, run_dir, f"check-summary-{browser_name}")

    # The same day both cards wait: Review names the day the next one is due.
    settle(page)
    open_review(page)
    assert page.locator("[data-testid=review-item]").count() == 0
    assert "The next item is due" in page.locator("[data-testid=review-next-due]").inner_text()
    shot(page, run_dir, f"review-same-day-{browser_name}")
    guard.check("check understanding")

    # The next day only the missed task is back; a month later the one that held is too.
    for days, due in ((1, [picked_task()]), (30, [picked_task(), produced_task()])):
        host = restart(ctx, host, lambda: host_factory(days_later=days))
        ctx, page, guard = open_desktop(launch(browser_name), host, route="start")
        page.clock.set_system_time(page.evaluate("Date.now()") / 1000 + days * DAY_MS / 1000)
        open_review(page)
        begin_review(page, len(due), T)
        item = page.locator("[data-testid=review-item]")
        assert item.get_attribute("data-task") == due[0]["id"]
        assert due[0]["prompt"] in item.inner_text()
        queue = page.locator("[data-testid=review]").get_attribute("data-queue").split()
        assert len(queue) == len(due), f"Review holds another number of items after {days} days: {queue}"
        shot(page, run_dir, f"review-day-{days}-{browser_name}")
        guard.check(f"review after {days} days")

    open_from_sidebar(page, thread)
    page.locator("[data-testid=sent-message]", has_text=QUESTION).wait_for(timeout=T)
    guard.check("a topic after a restart")
    ctx.close()

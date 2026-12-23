"""Every built-in topic, every task, through the real controls (stage 02, requirements 1 and 2).

For each task of the pack: a wrong answer (the pack's misconception) shows the cross and the
neutral verdict (the pack's repair text is not shown); the right answer shows the check; Next task opens
the following one. The last task leaves every task solved, and a reload keeps it all.
"""

from __future__ import annotations

import pytest

from answers import reload, TOPICS, enter, open_lesson, pack, per_browser, right_value, wrong_value
from support import BROWSERS, open_app

# The result lines of a task solved after a wrong answer (UX-FLOWS 9): typed answers, then picks.
AFTER_ANOTHER_TRY = {
    "Correct after another try. Try a fresh case later.",
    "Solved after more than one try. A fresh one will show what you can do on your own.",
}


@pytest.mark.parametrize(
    "browser_name,topic",
    [p for b in BROWSERS for p in per_browser(b, extra=list(TOPICS))],
)
def test_every_task_wrong_then_right(launch, origin, browser_name, topic):
    browser = launch(browser_name)
    ctx, page, guard = open_app(browser, origin, route=f"lesson&thread=t-{topic}")
    try:
        open_lesson(page, origin, topic)
        tasks = pack(topic)["tasks"]
        for i, task in enumerate(tasks):
            q = page.locator("[data-testid=question]")
            assert q.get_attribute("data-task") == task["id"], f"task {i} of {topic}"
            assert task["prompt"] in q.inner_text()

            wrong, repair = wrong_value(task)
            enter(page, topic, task["answer"], wrong)
            page.locator("[data-testid=feedback-wrong]").wait_for()
            assert page.locator("[data-testid=feedback-wrong]").inner_text().strip() == "Not correct.", f"{topic}/{task['id']} verdict"
            assert page.locator("[data-testid=repair]").count() == 0
            assert repair not in " ".join(q.inner_text().split()), f"{topic}/{task['id']} shows the repair"
            assert page.locator("[data-testid=feedback-correct]").count() == 0

            enter(page, topic, task["answer"], right_value(task["answer"]))
            page.locator("[data-testid=feedback-correct]").wait_for()
            assert page.locator("[data-testid=feedback-wrong]").count() == 0
            if i + 1 < len(tasks):
                page.locator("[data-testid=next-task]").click()
                page.wait_for_function(
                    "id => document.querySelector('[data-testid=question]')?.dataset.task === id", arg=tasks[i + 1]["id"]
                )

        # Every task solved: the topic counts as done, also after a reload (the browser store).
        # A first wrong answer makes every task one that was solved on a later try (UX-FLOWS 9).
        assert " ".join(page.locator("[data-testid=feedback-correct]").inner_text().split()) in AFTER_ANOTHER_TRY
        reload(page)
        open_lesson(page, origin, topic)
        page.locator("[data-testid=feedback-correct]").wait_for()
        guard.check(f"{browser_name} {topic}")
    finally:
        ctx.close()

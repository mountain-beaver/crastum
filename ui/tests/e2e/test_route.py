"""The way through the lessons: a new learner has the neural network goal, finishes a lesson with
one mistake and goes on with Next to the first unfinished step. The slip waits for the next day
(D-113): then the plan speaks of it and opens the missed task with other values."""

from __future__ import annotations

import json
from datetime import datetime, timezone
from pathlib import Path

import pytest

from support import goto, horizontal_overflow, open_app, shot, wait_settled

LESSON = json.loads((Path(__file__).resolve().parents[3] / "packs/lessons/functions.json").read_text())


def answer(page, task, value):
    box = page.locator(f"#task-{task['id']}")
    box.scroll_into_view_if_needed()
    kind = task["answer"]["kind"]
    if kind == "choice":
        box.locator(f"[data-testid=choice][data-key='{value}']").click()
    else:
        box.locator("[data-testid=answer-input]").fill(str(value))
    box.locator("[data-testid=course-check]").click()


def right(task):
    a = task["answer"]
    return a.get("correct") or a.get("expr") or a.get("value")


@pytest.mark.xdist_group("chromium")
@pytest.mark.parametrize("width,height", [(1440, 900), (393, 852)])
@pytest.mark.parametrize("theme", ["dark", "light"])
def test_the_way_through_the_lessons(launch, origin, shots, theme, width, height):
    ctx, page, guard = open_app(
        launch("chromium"), origin, viewport=(width, height), route="plan/route", theme=theme,
        color_scheme=theme, reduced_motion="reduce", seeded=False,
    )
    tag = f"{width}-{theme}"

    def picture(name):
        wait_settled(page)
        assert not horizontal_overflow(page), name
        shot(page, shots / f"{name}-{tag}.png", guard)

    try:
        plan = page.locator("[data-testid=plan-view]")
        plan.get_by_role("heading", name="How a neural network learns").wait_for()
        hero = page.locator("[data-testid=next-step]")
        assert "What a function is" in hero.inner_text()
        picture("plan-new")
        hero.get_by_role("button").first.click()
        page.locator("[data-testid=course]").wait_for()

        for i, task in enumerate(LESSON["tasks"]):
            if i == 0:
                answer(page, task, task["misconceptions"][0]["answers"][0])
                page.locator(f"#task-{task['id']}[data-state=wrong]").wait_for()
            answer(page, task, right(task))
            page.locator(f"#task-{task['id']}[data-state=done]").wait_for()

        onward = page.locator("[data-testid=course-next]")
        assert "The derivative as slope" in onward.inner_text()
        onward.scroll_into_view_if_needed()
        picture("lesson-end")
        onward.focus()
        page.keyboard.press("Enter")
        page.wait_for_function("() => document.querySelector('[data-testid=shell]').dataset.route === 'course/derivative'")

        goto(page, origin, "plan/route")
        assert "The derivative as slope" in hero.inner_text()
        now = page.evaluate("Date.now()")
        page.clock.install(time=datetime.fromtimestamp(now / 1000 + 26 * 3600, tz=timezone.utc))
        page.reload()
        hero.get_by_text("What a function is").first.wait_for()
        picture("plan-slip")
        goto(page, origin, "plan/map")
        page.locator("[data-testid=map-node][data-id=functions]").wait_for()
        assert page.locator("[data-testid=map-node]").count() == 17
        picture("map")

        goto(page, origin, "plan/route")
        hero.get_by_role("button").first.click()
        review = page.locator("[data-testid=review]")
        review.locator("[data-testid=answer-input]").wait_for()
        assert LESSON["tasks"][0]["prompt"] not in review.inner_text()
        picture("slip")
    finally:
        ctx.close()

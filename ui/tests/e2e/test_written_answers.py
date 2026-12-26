"""A number written the way a prompt writes it, through the real answer field of a course
lesson: the page sends the text, atlas-core reads it."""

from __future__ import annotations

import json

import pytest

from support import BROWSERS, ROOT, open_app

PACK = json.loads((ROOT / "packs" / "lessons" / "complexity.json").read_text())
TASK = "faster-machine"


@pytest.mark.parametrize("browser_name", BROWSERS)
def test_a_grouped_number_is_read_and_two_readings_are_asked_back(launch, origin, browser_name):
    key = next(t for t in PACK["tasks"] if t["id"] == TASK)["answer"]["value"]
    assert key >= 1000
    grouped = f"{key:,}"
    ctx, page, guard = open_app(launch(browser_name), origin, route="course/complexity")
    try:
        task = page.locator(f"[data-testid=course-task][data-task={TASK}]")
        field = task.get_by_test_id("answer-input")
        note = task.get_by_test_id("near-note")
        # A comma group reads as a thousand or a decimal: asked back, the text stays.
        field.fill(grouped)
        field.press("Enter")
        note.and_(page.locator("[data-why=separator]")).wait_for()
        assert field.input_value() == grouped
        assert task.get_attribute("data-state") == "open", "no attempt was recorded"
        # Spaces between the groups are one number, and it is right.
        field.fill(grouped.replace(",", " "))
        field.press("Enter")
        page.wait_for_selector(f"[data-testid=course-task][data-task={TASK}][data-state=done]")
        guard.check("written answers")
    finally:
        ctx.close()

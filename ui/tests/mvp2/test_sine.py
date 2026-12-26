"""Delight test, check 3: the Sine Ferris wheel inside the one interface, without a model and
with one (docs/mvp-v2/PRODUCT_SPEC.md, section 7)."""

from __future__ import annotations

import json
import math
import re

import pytest
from mvp2_support import ALL, T, connect_model, goto, open_desktop, settle, shot, wait_done

READING = re.compile(r"sin (\d+)°\s*([=≈])\s*(−?[\d.]+)")
CARD = "[data-testid=scene-card]"


def open_sine_from_sidebar(page):
    """The learner opens the sine lesson among the built-in topics of the sidebar."""
    goto(page, "start")
    fold = page.locator("[data-testid=builtin-fold]")
    if fold.get_attribute("aria-expanded") != "true":
        fold.click()
    item = page.locator("[data-testid=builtin-topic][data-topic=sine]")
    subject = page.locator("[data-subject]").filter(has=item).locator("[data-testid=subject-fold]")
    if subject.get_attribute("aria-expanded") != "true":
        subject.click()
    item.locator("[data-testid=builtin-open]").click()
    page.locator(f"{CARD} [data-testid=scene-slider]").wait_for(timeout=T)
    assert page.locator("[data-testid=shell]").count() == 1
    assert page.locator("[data-testid=sidebar]").count() == 1


def expect_angle(page, angle: int):
    """The learner reads the angle and the height, and the height is the sine of the angle."""
    page.wait_for_function(
        "([s, a]) => (document.querySelector(s)?.textContent || '').includes(`sin ${a}°`)",
        arg=[f"{CARD} [data-testid=scene-readout]", angle],
        timeout=T,
    )
    assert page.locator(CARD).count() == 1, "more than one live wheel"
    text = page.locator(f"{CARD} [data-testid=scene-readout]").inner_text()
    found = READING.search(text)
    assert found and int(found[1]) == angle, text
    shown = float(found[3].replace("−", "-"))
    assert abs(shown - math.sin(math.radians(angle))) <= 0.006, f"height at {angle}: {text}"
    picture = page.locator(f"{CARD} [data-testid=scene-canvas]").get_attribute("aria-label")
    assert f"Angle {angle} degrees, height {found[3]}" in picture, picture


def turn_by_keyboard(page, angle: int):
    """The learner sets the wheel with the slider: Home, then one degree per arrow press."""
    slider = page.locator(f"{CARD} [data-testid=scene-slider]")
    slider.focus()
    page.keyboard.press("Home")
    for _ in range(angle):
        page.keyboard.press("ArrowRight")
    expect_angle(page, angle)


def drag_the_cabin(page, start: int, end: int):
    """The learner takes the point on the wheel at `start` and drags it to `end`."""
    wheel = page.locator(f"{CARD} [data-testid=scene-canvas]")
    wheel.scroll_into_view_if_needed()
    box = wheel.bounding_box()
    width = float(wheel.get_attribute("viewBox").split()[2])

    def at(degrees: int):
        rad = math.radians(degrees)
        x, y = 149 + 103 * math.cos(rad), 138 - 103 * math.sin(rad)  # hub and radius of the drawing
        return box["x"] + x * box["width"] / width, box["y"] + y * box["height"] / 300

    page.mouse.move(*at(start))
    page.mouse.down()
    for degrees in range(start, end + 1, 30):
        page.mouse.move(*at(degrees), steps=3)
    page.mouse.move(*at(end))
    page.mouse.up()
    expect_angle(page, end)


def say(page, text: str):
    page.locator("[data-testid=composer-input]").fill(text)
    page.keyboard.press("Enter")


@pytest.mark.parametrize("browser_name", ALL)
def test_the_wheel_and_the_local_tutor_work_without_a_model(launch, host, open_model, run_dir, browser_name):
    """The learner turns the wheel by keyboard and by dragging and gets an answer with no model connected."""
    ctx, page, guard = open_desktop(launch(browser_name), host)
    open_sine_from_sidebar(page)
    turn_by_keyboard(page, 30)
    drag_the_cabin(page, 30, 270)
    shot(page, run_dir, f"sine-offline-moved-{browser_name}")

    say(page, "Why can sine be negative?")
    reply = page.locator("[data-testid=tutor-reply][data-source=offline]")
    reply.wait_for(timeout=T)
    assert "The hub is our zero" in reply.inner_text()
    # The answer moves the wheel as it speaks: from 150° to 210°, below the hub.
    reply.locator(CARD).wait_for(timeout=T)
    expect_angle(page, 210)
    turn_by_keyboard(page, 90)
    settle(page)
    assert page.locator("[data-testid=tutor-reply][data-source=model]").count() == 0
    assert open_model.requests() == []
    shot(page, run_dir, f"sine-offline-answer-{browser_name}")
    guard.check("sine without a model")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_a_model_reply_moves_the_wheel_in_the_same_conversation(launch, host, open_model, run_dir, browser_name):
    """The learner asks the connected model, the wheel goes to the asked angle and still turns by hand."""
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    connect_model(page, model)
    open_sine_from_sidebar(page)
    turn_by_keyboard(page, 30)
    thread = page.locator("[data-testid=shell]").get_attribute("data-thread")
    block = {"kind": "scene_update", "params": [150], "lens": "compare", "start": 30, "target": 150, "marks": [30, 150]}
    text = "\n".join(["Watch the point move.", "", "```atlas-visual", json.dumps(block), "```", "", "Now it stands at 150°."])
    model.script({"text": text, "chunks": 30, "delay_ms": 10})
    question = "Move the cabin to 150 degrees."
    say(page, question)
    done = wait_done(page)
    assert "Now it stands at 150°." in done.inner_text()
    done.locator(CARD).wait_for(timeout=T)
    expect_angle(page, 150)
    assert page.locator("[data-testid=shell]").get_attribute("data-thread") == thread
    feed = page.locator("[data-testid=lesson-feed]")
    assert feed.locator("[data-testid=sent-message]", has_text=question).count() == 1
    assert feed.locator("[data-testid=tutor-intro]").count() == 1
    assert len(model.requests()) == 1 and question in model.requests()[0]["user"]
    shot(page, run_dir, f"sine-model-moved-{browser_name}")
    turn_by_keyboard(page, 90)
    drag_the_cabin(page, 90, 270)
    shot(page, run_dir, f"sine-model-turned-{browser_name}")
    guard.check("sine with a model")
    ctx.close()

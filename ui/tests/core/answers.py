"""Entering answers through the real controls, from the answer keys of the built-in packs.

The tests read packs/*.json for what to enter; the app never sees these keys: it grades
through atlas-core and the tests check what the receipts made the screen show.
"""

from __future__ import annotations

import json
from pathlib import Path

import pytest

from support import BROWSERS, ROOT, goto

PACKS = ROOT / "packs"
TOPICS = ("sine", "parabola", "slope", "harmonic", "ohm", "binary-search", "powers-of-two")

# Explorer slider of each topic: minimum and step (ui/src/lib/demo/topics.ts), and how a core
# scene goal maps to (slider value, second parameter).
SLIDER = {
    "sine": (0, 1, lambda g: (g[0], None)),
    "parabola": (-3, 1, lambda g: (g[1], g[2])),
    "slope": (-3, 0.5, lambda g: (g[0] / 2, g[1])),
    "harmonic": (0, 1, lambda g: (g[0], None)),
    "ohm": (0, 1, lambda g: (g[0], None)),
    "binary-search": (0, 1, lambda g: (g[0], None)),
    "powers-of-two": (0, 1, lambda g: (g[0], None)),
}
SHIFT_MIN = -3


def pack(topic: str) -> dict:
    return json.loads((PACKS / f"{topic}.json").read_text())


def per_browser(*browsers, extra=None):
    out = []
    for b in browsers or BROWSERS:
        for x in extra or [None]:
            args = (b, x) if extra else (b,)
            name = f"{b}-{x}" if extra else b
            out.append(pytest.param(*args, id=name, marks=pytest.mark.xdist_group(b)))
    return out


def open_lesson(page, origin, topic: str):
    goto(page, origin, f"lesson&thread=t-{topic}")
    page.wait_for_selector("[data-testid=scene-canvas]:is([data-draws], svg)")
    page.wait_for_selector("[data-testid=question][data-task]", timeout=15000)


def reload(page):
    """Reloads and waits until the app is ready, so the next navigation never cancels the
    core's start-up fetch (WebKit reports a cancelled fetch as a page error)."""
    page.reload()
    page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=15000)


def set_range(page, selector: str, steps: int):
    """Home, then `steps` presses of the right arrow, on a range input (keyboard only)."""
    el = page.locator(selector)
    el.focus()
    page.keyboard.press("Home")
    for _ in range(int(round(steps))):
        page.keyboard.press("ArrowRight")


def set_scene(page, topic: str, goal: list):
    lo, step, to_slider = SLIDER[topic]
    value, shift = to_slider(goal)
    set_range(page, "[data-testid=scene-slider]", (value - lo) / step)
    if shift is not None:
        set_range(page, "[data-testid=scene-shift]", shift - SHIFT_MIN)


def order_sequence(page, target: list[str]):
    """Moves items with their Move up buttons until the list reads `target`."""
    for i, key in enumerate(target):
        keys = page.locator("[data-testid=sequence-item]").evaluate_all("els => els.map(e => e.dataset.key)")
        j = keys.index(key)
        for _ in range(j - i):
            page.locator(f"[data-testid=sequence-item][data-key='{key}'] [data-move=up]").click()


def text_of(v) -> str:
    return str(v).replace("-", "−") if isinstance(v, (int, float)) else str(v)


def enter(page, topic: str, answer: dict, value, *, check="[data-testid=check]"):
    """Enters `value` (in the form of the pack's answer key) for an answer of `answer['kind']` and submits it."""
    kind = answer["kind"]
    if kind == "scene":
        set_scene(page, topic, value)
        page.locator(check).click()
    elif kind in ("numeric", "integer"):
        field = page.locator("[data-testid=answer-input]")
        field.fill(text_of(value))
        field.press("Enter")
    elif kind == "expression":
        field = page.locator("[data-testid=answer-input]")
        field.fill(value)
        field.press("Enter")
    elif kind == "boolean":
        # A choice only selects; Check sends it (the lesson's answer row, as the exam and the review).
        page.locator(f"[data-testid=choice][data-key='{str(bool(value)).lower()}']").click()
        page.locator(check).click()
    elif kind == "choice":
        page.locator(f"[data-testid=choice][data-key='{value}']").click()
        page.locator(check).click()
    elif kind == "multi_select":
        for el in page.locator("[data-testid=option][aria-pressed=true]").all():
            el.click()
        for key in value:
            page.locator(f"[data-testid=option][data-key='{key}']").click()
        page.locator(check).click()
    elif kind == "sequence":
        order_sequence(page, value)
        page.locator(check).click()
    else:
        raise AssertionError(f"unknown answer kind {kind}")


def right_value(answer: dict):
    kind = answer["kind"]
    if kind == "scene":
        return answer["goal"]
    if kind in ("numeric", "integer", "boolean"):
        return answer["value"]
    if kind in ("choice", "multi_select"):
        return answer["correct"]
    if kind == "sequence":
        return answer["order"]
    if kind == "expression":
        return answer["expr"]
    raise AssertionError(kind)


def wrong_value(task: dict):
    """A wrong answer with a known repair: the first misconception answer of the task."""
    mis = task["misconceptions"][0]
    return mis["answers"][0], mis["repair"]


EXAM_NEXT = "[data-testid=exam-next]"


def exam_task(page, topic: str) -> dict:
    """The pack task the exam item on screen shows (items carry no key: found by prompt)."""
    prompt = page.locator("#exam-question").inner_text()
    return next(x for x in pack(topic)["tasks"] if x["prompt"] == prompt)


def answer_exam_item(page, topic: str, right: bool = True):
    """Answers the exam item on screen through its controls, then Next."""
    task = exam_task(page, topic)
    a = task["answer"]
    value = right_value(a) if right else wrong_value(task)[0]
    if a["kind"] in ("choice", "boolean"):
        key = value if a["kind"] == "choice" else str(bool(value)).lower()
        page.locator(f"[data-testid=choice][data-key='{key}']").click()
        page.locator(EXAM_NEXT).click()
    else:
        enter(page, topic, a, value, check=EXAM_NEXT)


def exam_cursor(page) -> str | None:
    bar = page.locator("[data-testid=exam] [role=progressbar]")
    return bar.get_attribute("aria-valuenow") if bar.count() else None


def finish_exam(page, topic: str, wrong: tuple[int, ...] = ()):
    """Answers every remaining item (the ones at the given positions wrong) until the recap."""
    for _ in range(50):
        if page.locator("#recap-heading").count():
            return
        page.locator("[data-testid=exam]").wait_for()
        before = exam_cursor(page)
        answer_exam_item(page, topic, right=int(before or 0) not in wrong)
        page.wait_for_function(
            """b => !!document.querySelector('#recap-heading') ||
              document.querySelector('[data-testid=exam] [role=progressbar]')?.getAttribute('aria-valuenow') !== b""",
            arg=before,
        )
    raise AssertionError("the exam did not finish")

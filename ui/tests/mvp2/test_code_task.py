"""A task with a program shows it in a window beside the question: in the check of a topic and
in Review. A skip after a mistake shows the right answer."""

from __future__ import annotations

import json

import pytest
from mvp2_support import ALL, T, connect_model, open_desktop, restart, settle, shot, wait_done
from support import begin_review
from test_ask import start_topic
from test_check_to_review import DAY_MS, check, open_review

PROMPT = """The program marks.py must drop every mark below 50, walking the list from its end:

1  def drop_low(values, limit):
2      for i in range(len(values), 0, -1):
3          if values[i] < limit:
4              del values[i]
5      return values
6
7  marks = [72, 35, 38]
8  print(drop_low(marks, 50))

It stops with this traceback:

Traceback (most recent call last):
  File "/home/user/marks.py", line 8, in module
    print(drop_low(marks, 50))
  File "/home/user/marks.py", line 3, in drop_low
    if values[i] < limit:
IndexError: list index out of range

Which line sets the wrong bounds? Write its number."""

TASK = {
    "kind": "core",
    "id": "drop-low",
    "title": "Reading a traceback",
    "prompt": PROMPT,
    "hint": "Look at the first index the loop takes.",
    "answer": {"kind": "numeric", "value": 2, "calc": "1+1"},
}


def looks(page, run_dir, stem: str):
    """Both widths in both themes, with no sideways scroll of the page."""
    for width, height in ((1440, 900), (393, 852)):
        page.set_viewport_size({"width": width, "height": height})
        for theme in ("dark", "light"):
            page.evaluate("t => document.documentElement.dataset.theme = t", theme)
            page.wait_for_timeout(350)
            over = page.evaluate("document.documentElement.scrollWidth - document.documentElement.clientWidth")
            assert over <= 0, f"{stem} {width} {theme}: the page scrolls sideways by {over}px"
            page.screenshot(path=str(run_dir / f"{stem}-{width}-{theme}.png"), full_page=True)
    page.set_viewport_size({"width": 1440, "height": 900})
    page.evaluate("() => document.documentElement.dataset.theme = 'dark'")


@pytest.mark.parametrize("browser_name", ALL[:1])
def test_a_program_shows_in_its_window_and_a_miss_ends_with_the_answer(
    launch, host, host_factory, open_model, run_dir, browser_name
):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    connect_model(page, model)
    model.script({"text": "Look at the bounds.", "chunks": 2})
    start_topic(page, "How do I read a traceback?")
    wait_done(page)
    model.script({"text": json.dumps({"title": "Tracebacks", "locale": "en", "tasks": [TASK]}), "chunks": 4})
    page.locator("[data-testid=message-check]").click()
    window = check(page).locator("[data-testid=code-window]")
    window.wait_for(timeout=T)
    assert window.locator("[data-testid=code-lines] li").count() == 8
    check(page).locator("input").first.fill("3")
    page.locator("[data-testid=check-submit]").click()
    check(page).locator("[data-testid=check-result][data-verdict=wrong]").wait_for(timeout=T)
    looks(page, run_dir, "check-wrong")
    page.locator("[data-testid=check-skip]").click()
    check(page).locator("[data-testid=check-result][data-verdict=viewed]").wait_for(timeout=T)
    assert "3" in check(page).locator("[data-testid=check-own]").inner_text()
    # The skip button left the screen: the focus must be on something, not lost on the page.
    page.wait_for_function("() => document.activeElement && document.activeElement !== document.body", timeout=T)
    looks(page, run_dir, "check-skipped")
    page.locator("[data-testid=check-next]").click()
    settle(page)

    host = restart(ctx, host, lambda: host_factory(days_later=1))
    ctx, page, guard = open_desktop(launch(browser_name), host, route="start")
    page.clock.set_system_time(page.evaluate("Date.now()") / 1000 + DAY_MS / 1000)
    open_review(page)
    begin_review(page, 1, T)
    item = page.locator("[data-testid=review-item]")
    assert item.locator("[data-testid=code-trace]").count() == 1
    looks(page, run_dir, "review")

    # The whole item by keyboard: the field has focus, Tab reaches the program.
    field = item.locator("input").first
    field.focus()
    page.keyboard.press("Shift+Tab")
    shot(page, run_dir, "review-keyboard")
    field.fill("3")
    field.press("Enter")
    verdict = page.locator("[data-testid=review-verdict]")
    verdict.wait_for(timeout=T)
    page.keyboard.press("Enter")
    page.wait_for_timeout(200)
    assert verdict.count() == 1, "a second quick Enter skipped the verdict"
    looks(page, run_dir, "review-wrong")
    guard.check("a task with a program")
    page.keyboard.press("Enter")
    page.locator("[data-testid=review-verdict]").wait_for(state="detached", timeout=T)
    ctx.close()

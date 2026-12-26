"""A press answers at once: a choice does not wait for a dialog to fade or for the store."""

from __future__ import annotations

import pytest
from support import open_app

def next_frame(page, act: str, read: str):
    """Runs `act` in the page, lets one frame be painted and returns what `read` sees then."""
    return page.evaluate(
        f"""async () => {{ {act}
          await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))
          return {read} }}"""
    )


def start(page):
    page.locator("[data-testid=sidebar]").get_by_role("button", name="New topic", exact=True).click()


def new_topic(page, words: str):
    start(page)
    page.get_by_test_id("start-input").fill(words)
    page.keyboard.press("Enter")
    page.get_by_test_id("topic-row").filter(has_text=words).wait_for()


def ask_delete(page, words: str):
    row = page.get_by_test_id("topic-row").filter(has_text=words)
    row.get_by_test_id("topic-menu").click()
    page.get_by_role("menuitem", name="Delete").click()
    page.get_by_test_id("topic-delete-confirm").wait_for()
    page.wait_for_timeout(400)  # the dialog has arrived


@pytest.fixture
def app(launch, origin):
    ctx, page, guard = open_app(launch("chromium"), origin, route="start")
    page.wait_for_load_state("networkidle")  # the other screens are read ahead
    yield page
    assert not guard.problems, guard.problems
    ctx.close()


def test_delete_acts_at_the_press(app):
    new_topic(app, "Delete me")
    ask_delete(app, "Delete me")
    seen = next_frame(app, "document.querySelector('[data-testid=topic-delete-confirm]').click()", "[!!document.querySelector('dialog[open]'), [...document.querySelectorAll('[data-testid=topic-row]')].filter(r => r.textContent.includes('Delete me')).length]")
    assert seen == [False, 0]
    assert app.evaluate("document.activeElement.textContent.trim()") == "My topics"


def test_second_click_of_a_double_click_stays_off_the_page(app):
    new_topic(app, "Double click")
    ask_delete(app, "Double click")
    app.evaluate("""() => { window.below = 0
      for (const type of ['mousedown', 'click']) addEventListener(type, (e) => { if (!e.target.closest('dialog')) window.below++ }) }""")
    app.get_by_test_id("topic-delete-confirm").dblclick()
    app.wait_for_timeout(300)
    assert app.evaluate("window.below") == 0


def test_search_choice_acts_at_the_press_and_escape_still_fades(app):
    new_topic(app, "Findable words")
    start(app)
    app.keyboard.press("Control+k")
    app.keyboard.type("Findable words")
    app.wait_for_timeout(300)
    seen = next_frame(app, "document.querySelector('dialog[open] input').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))", "[!!document.querySelector('dialog[open]'), !!document.querySelector('[data-testid=composer-input]')]")
    assert seen == [False, True]
    app.keyboard.press("Control+k")
    app.wait_for_timeout(300)
    fading = next_frame(app, "document.querySelector('dialog[open] input').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))", "!!document.querySelector('dialog[open]')")
    assert fading is True


def test_first_question_is_on_screen_at_the_press(app):
    start(app)
    app.get_by_test_id("start-input").fill("Why is the sky blue?")
    seen = next_frame(
        app,
        "document.querySelector('[data-testid=start-submit]').click()",
        "[!!document.querySelector('[data-testid=start-input]'), document.querySelector('#main').textContent.includes('Why is the sky blue?')]",
    )
    assert seen == [False, True]


@pytest.mark.parametrize("width", [393, 1440])
def test_refused_save_returns_the_question_and_says_so(launch, origin, shots, width):
    ctx, page, guard = open_app(launch("chromium"), origin, route="start", viewport=(width, 852))
    words = "Lost question? " + "Donaudampfschifffahrt" * 4
    page.get_by_test_id("start-input").fill(words)
    page.evaluate("() => { Storage.prototype.setItem = () => { throw new DOMException('full', 'QuotaExceededError') } }")
    page.keyboard.press("Enter")
    page.get_by_role("alert").filter(has_text="Your question is back").wait_for()
    assert page.get_by_test_id("start-input").input_value() == words
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    page.screenshot(path=str(shots / f"refused-question-{width}.png"))
    ctx.close()

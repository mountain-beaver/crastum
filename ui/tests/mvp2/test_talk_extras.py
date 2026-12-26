"""The small helps of a conversation (D-132, stages 1 and 2): a question about a selected phrase
or a checked task, a note where a drawing was lost, the state of a topic in the list, the
shortcuts, the topic as a Markdown file. In the narrow and the wide window."""

from __future__ import annotations

import json

import pytest
from mvp2_support import ALL, T, VIEWPORTS, connect_model, open_desktop, settle, shot, wait_done
from test_ask import start_topic, topic_row
from test_check_to_review import pick, picked_task, produced_task
from test_topics import open_sidebar

QUESTION = "How steep is a line?"
PHRASE = "the slope tells how fast it climbs"
REPLY = f"""For a line, {PHRASE}: $k$ units up for one to the right.

```atlas-visual
{{"kind": "function_plot", "title": 
```

Try it with your own numbers."""

SELECT = """(phrase) => {
  const walk = document.createTreeWalker(document.querySelector('[data-testid=reply-text]'), NodeFilter.SHOW_TEXT)
  for (let n; (n = walk.nextNode()); ) {
    const at = n.data.indexOf(phrase)
    if (at < 0) continue
    const range = document.createRange()
    range.setStart(n, at)
    range.setEnd(n, at + phrase.length)
    const s = getSelection()
    s.removeAllRanges()
    s.addRange(range)
    return true
  }
  return false
}"""


@pytest.mark.parametrize("viewport", VIEWPORTS)
@pytest.mark.parametrize("browser_name", ALL)
def test_a_phrase_and_a_checked_task_become_questions(launch, host, open_model, run_dir, browser_name, viewport):
    model = open_model
    tag = f"{browser_name}-{viewport[0]}"
    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=viewport)
    connect_model(page, model)
    model.script({"text": REPLY, "chunks": 5})
    start_topic(page, QUESTION)
    wait_done(page)
    page.locator("[data-testid=visual-failed]").wait_for(timeout=T)
    shot(page, run_dir, f"lost-drawing-{tag}")

    # A phrase of the answer: the button is there only while something is selected.
    quote = page.locator("[data-testid=composer-quote]")
    assert quote.count() == 0
    assert page.evaluate(SELECT, PHRASE)
    quote.wait_for(timeout=T)
    shot(page, run_dir, f"phrase-{tag}")
    quote.click()
    page.wait_for_function("() => document.activeElement?.dataset.testid === 'composer-input'", timeout=T)
    assert quote.count() == 0
    shot(page, run_dir, f"phrase-attached-{tag}")
    model.script({"text": "Because it is climb over run.", "chunks": 2})
    page.keyboard.type("Why?")
    page.keyboard.press("Enter")
    wait_done(page, count=2)
    assert PHRASE in model.asked()[-1]["user"]

    # A task: only after its verdict.
    model.script({"text": json.dumps({"title": "Slope", "locale": "en", "tasks": [picked_task(), produced_task()]}), "chunks": 2})
    page.locator("[data-testid=message-check]").last.click()
    page.locator("[data-testid=micro-check][data-phase=open]").wait_for(timeout=T)
    ask = page.locator("[data-testid=check-ask]")
    assert ask.count() == 0
    pick(page, "b", "wrong")
    assert ask.count() == 0
    pick(page, "a", "correct")
    ask.scroll_into_view_if_needed()
    shot(page, run_dir, f"task-{tag}")
    ask.click()
    page.wait_for_function("() => document.activeElement?.dataset.testid === 'composer-input'", timeout=T)
    model.script({"text": "Parts of one size add up.", "chunks": 2})
    page.keyboard.type("Why not any two?")
    page.keyboard.press("Enter")
    wait_done(page, count=3)
    assert picked_task()["prompt"] in model.asked()[-1]["user"]
    settle(page)
    guard.check("questions about a phrase and a task")
    ctx.close()


@pytest.mark.parametrize("viewport", VIEWPORTS)
@pytest.mark.parametrize("browser_name", ALL)
def test_a_topic_shows_a_new_answer_and_becomes_a_file(launch, host, open_model, run_dir, browser_name, viewport):
    model = open_model
    tag = f"{browser_name}-{viewport[0]}"
    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=viewport)
    connect_model(page, model)
    model.script({"text": REPLY, "chunks": 40, "delay_ms": 50})
    first = start_topic(page, QUESTION)
    open_sidebar(page)
    page.locator("[data-testid=nav-practice]").click()
    open_sidebar(page)
    status = topic_row(page, first).locator("[data-testid=topic-status]")
    page.wait_for_function(
        "() => document.querySelector('[data-testid=sidebar] [data-testid=topic-status]')?.dataset.status === 'new'",
        timeout=T,
    )
    shot(page, run_dir, f"new-answer-{tag}")
    row = topic_row(page, first)
    row.hover()
    row.locator("[data-testid=topic-menu]").click()
    page.locator("[data-testid=topic-export]").wait_for(timeout=T)
    shot(page, run_dir, f"menu-{tag}")
    page.locator("[data-testid=topic-export]").click()
    page.locator("[data-testid=toast]", has_text=f"fixture-{first}.md").wait_for(timeout=T)
    text = (host.data / f"fixture-{first}.md").read_text(encoding="utf-8")
    assert PHRASE in text and "$k$" in text and "atlas-visual" not in text, text
    row.locator("[data-testid=topic-open]").click()
    page.locator("[data-testid=own-topic]").wait_for(timeout=T)
    assert status.count() == 0

    page.locator("[data-testid=reply-text]").first.click()
    page.keyboard.press("?")
    page.locator("[data-testid=shortcuts-dialog]").wait_for(timeout=T)
    shot(page, run_dir, f"shortcuts-{tag}")
    page.keyboard.press("Escape")
    page.locator("[data-testid=shortcuts-dialog]").wait_for(state="hidden", timeout=T)
    settle(page)
    guard.check("a new answer and a file")
    ctx.close()

"""Delight test, check 5, the sidebar: the learner renames, pins, deletes and finds their topics
on a phone and on a desktop, and nothing is cut off (docs/mvp-v2/PRODUCT_SPEC.md, section 7)."""

from __future__ import annotations

import pytest
from mvp2_support import ALL, T, VIEWPORTS, connect_model, goto, open_desktop, restart, settle, shot, wait_done
from test_ask import start_topic, topic_row

QUARTERS = "How do I add one quarter and one half?"
CIRCLE = "How do I find the area of a circle?"
PRIMES = "Why are there infinitely many primes?"
RENAMED = "Четверти и половины"
LONG = "Почему квадраты катетов прямоугольного треугольника всегда дают квадрат гипотенузы, а высокопревосходительствование нет"

ROWS = """() => [...document.querySelectorAll('[data-testid=sidebar] [data-testid=topic-row]')].map((row) =>
  [row.dataset.topicId, row.querySelector('.title').textContent.trim(), !!row.querySelector('.pinned')])"""

# What sticks out of the sidebar or scrolls sideways in it, and how the long title is cut.
FIT = """(id) => {
  const sidebar = document.querySelector('[data-testid=sidebar]')
  const row = sidebar.querySelector(`[data-testid=topic-row][data-topic-id="${id}"]`)
  const title = row.querySelector('.title')
  const edge = sidebar.getBoundingClientRect()
  const parts = [row, ...row.querySelectorAll('button, .title')]
  return {
    cut: title.scrollWidth > title.clientWidth,
    overflow: getComputedStyle(title).textOverflow,
    outside: parts.filter((e) => { const r = e.getBoundingClientRect(); return r.left < edge.left - 0.5 || r.right > edge.right + 0.5 })
      .map((e) => e.dataset.testid || e.className),
    scrolling: [sidebar, ...sidebar.querySelectorAll('*')].filter((e) => e.scrollWidth > e.clientWidth + 1
      && ['auto', 'scroll'].includes(getComputedStyle(e).overflowX)).map((e) => e.className),
  }
}"""


def open_sidebar(page):
    """The learner looks at the sidebar: a drawer in a narrow window."""
    sidebar = page.locator("[data-testid=sidebar]")
    if sidebar.get_attribute("data-state") == "closed":
        page.locator("[data-testid=header-sidebar-toggle]").click()
    page.locator("[data-testid=sidebar][data-state=open]").wait_for(timeout=T)


def new_topic(page, model, question: str) -> str:
    """The learner asks a new question and gets their answer."""
    model.script({"text": "Start from the definition.", "chunks": 3})
    thread = start_topic(page, question)
    wait_done(page)
    settle(page)
    return thread


def expect_rows(page, rows: list[tuple[str, str, bool]]):
    """The learner sees exactly these topics, in this order, with these titles and pins."""
    want = [list(row) for row in rows]
    try:
        page.wait_for_function(f"(want) => JSON.stringify(({ROWS})()) === JSON.stringify(want)", arg=want, timeout=T)
    except Exception:
        assert page.evaluate(ROWS) == want
        raise


def choose(page, thread: str, action: str):
    """The learner opens the menu of a topic and picks an action."""
    row = topic_row(page, thread)
    row.hover()
    row.locator("[data-testid=topic-menu]").click()
    page.locator(f"[data-testid=topic-{action}]").click()


def rename(page, thread: str, title: str):
    choose(page, thread, "rename")
    field = page.locator("[data-testid=topic-rename-input]")
    field.fill(title)
    page.locator("[data-testid=topic-rename-save]").click()
    field.wait_for(state="hidden", timeout=T)
    settle(page)


def delete(page, thread: str):
    """The learner thinks twice, then deletes the topic for good."""
    choose(page, thread, "delete")
    page.locator("[data-testid=topic-delete-cancel]").click()
    page.locator("[data-testid=topic-delete-confirm]").wait_for(state="hidden", timeout=T)
    assert topic_row(page, thread).count() == 1, "Cancel deleted the topic"
    choose(page, thread, "delete")
    page.locator("[data-testid=topic-delete-confirm]").click()
    topic_row(page, thread).wait_for(state="detached", timeout=T)
    settle(page)


def focus_header(page):
    page.locator("[data-testid=theme-toggle]").focus()


def search_field(page):
    return page.locator("dialog[open] [role=combobox]")


def find_by_name(page, thread: str, name: str):
    """The learner presses Ctrl+K, types the new name and opens the topic with Enter."""
    goto(page, "start")
    focus_header(page)
    page.keyboard.press("Control+k")
    search_field(page).wait_for(timeout=T)
    page.keyboard.type(name)
    first = page.locator("[data-testid=search-result][aria-selected=true]")
    page.locator(f"[data-testid=search-result][aria-selected=true][data-key='topic-{thread}']").wait_for(timeout=T)
    assert name in first.inner_text()
    page.keyboard.press("Enter")
    page.wait_for_function(
        "t => document.querySelector('[data-testid=shell]')?.dataset.thread === t", arg=thread, timeout=T
    )
    page.locator("[data-testid=own-topic]").wait_for(timeout=T)


def leave_search(page):
    """The learner opens search, changes their mind and is back where they were."""
    search_field(page).wait_for(state="hidden", timeout=T)
    focus_header(page)
    page.keyboard.press("Control+k")
    search_field(page).wait_for(timeout=T)
    page.keyboard.press("Escape")
    page.wait_for_function("() => !document.querySelector('dialog[open]')", timeout=T)
    page.wait_for_function("() => document.activeElement?.dataset.testid === 'theme-toggle'", timeout=T)


def expect_cut_inside(page, thread: str):
    """The learner sees a long title end in an ellipsis with everything else still in reach."""
    found = page.evaluate(FIT, thread)
    assert found == {"cut": True, "overflow": "ellipsis", "outside": [], "scrolling": []}, found


def reach_menu_by_keyboard(page, thread: str):
    """The learner tabs from the long title to its menu, opens it and leaves it."""
    row = topic_row(page, thread)
    row.locator("[data-testid=topic-open]").focus()
    page.keyboard.press("Tab")
    button = row.locator("[data-testid=topic-menu]")
    assert button.evaluate("e => e === document.activeElement"), "Tab does not reach the menu of the row"
    button.wait_for(state="visible", timeout=T)
    page.keyboard.press("Enter")
    page.wait_for_function("() => document.activeElement?.dataset.testid === 'topic-rename'", timeout=T)
    page.keyboard.press("Escape")
    page.locator("[data-testid=topic-rename]").wait_for(state="detached", timeout=T)
    assert button.evaluate("e => e === document.activeElement"), "focus did not return to the menu button"


@pytest.mark.parametrize("viewport", VIEWPORTS)
@pytest.mark.parametrize("browser_name", ALL)
def test_a_learner_renames_pins_deletes_and_finds_their_topics(
    launch, host, host_factory, open_model, run_dir, browser_name, viewport
):
    """The learner tidies their topics, finds one by its new name and restarts the app."""
    model = open_model
    tag = f"{browser_name}-{viewport[0]}"
    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=viewport)
    connect_model(page, model)
    quarters = new_topic(page, model, QUARTERS)
    circle = new_topic(page, model, CIRCLE)
    open_sidebar(page)
    expect_rows(page, [(circle, CIRCLE, False), (quarters, QUARTERS, False)])

    rename(page, quarters, RENAMED)
    open_sidebar(page)
    page.locator("[data-testid=sidebar] [data-testid=topic-row]", has_text=RENAMED).wait_for(timeout=T)
    choose(page, quarters, "pin")
    settle(page)
    page.wait_for_function(f"() => ({ROWS})()[0]?.[2] === true", timeout=T)
    expect_rows(page, [(quarters, RENAMED, True), (circle, CIRCLE, False)])
    choose(page, quarters, "export")
    saved = f"fixture-{quarters}.md"
    page.locator("[data-testid=toast]", has_text=saved).wait_for(timeout=T)
    text = (host.data / saved).read_text(encoding="utf-8")
    assert text.startswith(f"# {RENAMED}\n") and QUARTERS in text and "**Tutor**" in text, text
    delete(page, circle)
    open_sidebar(page)
    expect_rows(page, [(quarters, RENAMED, True)])

    # A newer topic stays below the pinned one.
    primes = new_topic(page, model, PRIMES)
    open_sidebar(page)
    expect_rows(page, [(quarters, RENAMED, True), (primes, PRIMES, False)])
    shot(page, run_dir, f"topics-tidied-{tag}")

    find_by_name(page, quarters, RENAMED)
    leave_search(page)

    goto(page, "start")
    open_sidebar(page)
    rename(page, primes, LONG)
    open_sidebar(page)
    kept = [(quarters, RENAMED, True), (primes, LONG, False)]
    page.locator("[data-testid=sidebar] [data-testid=topic-row]", has_text=LONG).wait_for(timeout=T)
    expect_rows(page, kept)
    expect_cut_inside(page, primes)
    reach_menu_by_keyboard(page, primes)
    shot(page, run_dir, f"topics-long-title-{tag}")
    guard.check("topics")

    host = restart(ctx, host, host_factory)
    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=viewport, route="start")
    open_sidebar(page)
    expect_rows(page, kept)
    expect_cut_inside(page, primes)
    shot(page, run_dir, f"topics-restarted-{tag}")
    guard.check("topics after a restart")
    ctx.close()

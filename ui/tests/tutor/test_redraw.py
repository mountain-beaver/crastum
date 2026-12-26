"""Browser tests for redrawing reply visuals and post-render SVG diagram linting.

Runs against the real fixture host and loopback fixture model in Chromium, Firefox and WebKit.
"""

from __future__ import annotations

import json
from pathlib import Path

import pytest
from conftest import dump, open_desktop
from test_tutor import ALL, T, add_provider, focused_on, open_sine

FIRST_SVG = {
    "kind": "svg",
    "title": "First diagram",
    "svg": (
        "<svg viewBox='0 0 240 120'>"
        "<rect x='20' y='20' width='200' height='80' fill='none' stroke='currentColor' stroke-width='2'/>"
        "<text x='120' y='65' font-size='14' text-anchor='middle'>First</text>"
        "</svg>"
    ),
}

FIXED_SVG = {
    "kind": "svg",
    "title": "Fixed diagram",
    "svg": (
        "<svg viewBox='0 0 240 120'>"
        "<circle cx='120' cy='60' r='40' fill='none' stroke='currentColor' stroke-width='2'/>"
        "<text x='120' y='65' font-size='14' text-anchor='middle'>Fixed</text>"
        "</svg>"
    ),
}

BAD_LINT_SVG = {
    "kind": "svg",
    "title": "Crowded diagram",
    "svg": (
        "<svg viewBox='0 0 200 100'>"
        "<rect x='10' y='10' width='180' height='80' fill='none' stroke='currentColor' stroke-width='2'/>"
        "<text x='30' y='48' font-size='16'>Alpha label</text>"
        "<text x='34' y='50' font-size='16'>Beta label</text>"
        "<text x='185' y='84' font-size='14'>Clipped outside edge</text>"
        "</svg>"
    ),
}

CLEAN_LINT_SVG = {
    "kind": "svg",
    "title": "Clean diagram",
    "svg": (
        "<svg viewBox='0 0 240 120'>"
        "<rect x='20' y='20' width='200' height='80' fill='none' stroke='currentColor' stroke-width='2'/>"
        "<text x='60' y='52' font-size='14'>Top</text>"
        "<text x='160' y='86' font-size='14'>Bottom</text>"
        "</svg>"
    ),
}

BROKEN_SVG = {
    "kind": "svg",
    "title": "Unsafe",
    "svg": "<script>alert(1)</script>",
}

RECOVERED_SVG = {
    "kind": "svg",
    "title": "Recovered diagram",
    "svg": (
        "<svg viewBox='0 0 220 110'>"
        "<circle cx='110' cy='55' r='34' fill='none' stroke='currentColor' stroke-width='2'/>"
        "<text x='110' y='60' font-size='14' text-anchor='middle'>Recovered</text>"
        "</svg>"
    ),
}

SCENE_UPDATE = {
    "kind": "scene_update",
    "scene": "unit_circle",
    "params": [60],
    "marks": [],
}


def visual_fence(block: dict) -> str:
    return f"```atlas-visual\n{json.dumps(block)}\n```"


def wait_done(page, *, count: int = 1):
    page.wait_for_function(
        "n => document.querySelectorAll('[data-testid=tutor-reply][data-source=model][data-state=done]').length >= n",
        arg=count,
        timeout=T,
    )
    return page.locator("[data-testid=tutor-reply][data-source=model][data-state=done]").last


def ask(page, text: str):
    page.locator("[data-testid=composer-input]").fill(text)
    page.locator("[data-testid=composer-send]").click()


def set_theme(page, theme: str):
    page.evaluate(
        "t => { localStorage.setItem('atlas.demo.theme', t); document.documentElement.dataset.theme = t; }",
        theme,
    )


def snap_matrix(page, run_dir: Path, prefix: str, *, before_snap=None):
    """Captures 1440 and 393 px screenshots in dark and light themes."""
    for width, height in ((1440, 900), (393, 852)):
        page.set_viewport_size({"width": width, "height": height})
        for theme in ("dark", "light"):
            set_theme(page, theme)
            if before_snap:
                before_snap()
            page.wait_for_timeout(150)
            page.screenshot(path=str(run_dir / f"{prefix}-{width}-{theme}.png"))
    page.set_viewport_size({"width": 1440, "height": 900})
    set_theme(page, "dark")


def tab_to_redraw_icon(page, card):
    """Focuses the diagram card and tabs to its redraw icon button."""
    card.scroll_into_view_if_needed()
    # Focus the element just before the button so Tab moves directly into the card's controls.
    card.locator("figcaption").evaluate("el => { el.tabIndex = -1; el.focus(); }")
    for _ in range(10):
        page.keyboard.press("Tab")
        is_icon = page.evaluate("() => document.activeElement?.dataset?.testid === 'redraw-open'")
        if is_icon:
            return
    raise AssertionError("redraw-open icon was not reachable by Tab")


@pytest.mark.parametrize("browser_name", ALL)
def test_redraw_keyboard_toggle_and_reload(launch, host, open_model, run_dir, browser_name):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    open_sine(page)

    model.script(
        {"text": f"Here is the first drawing.\n\n{visual_fence(FIRST_SVG)}", "chunks": 6},
        {"text": json.dumps(FIXED_SVG), "chunks": 4},
    )
    ask(page, "Draw a box.")
    reply = wait_done(page)
    card = reply.locator("[data-testid=diagram-card]")
    card.wait_for(timeout=T)
    assert "First diagram" in card.inner_text()
    assert card.locator("svg rect").count() == 1

    # Reach the redraw icon by keyboard and open its menu.
    tab_to_redraw_icon(page, card)
    trigger = card.locator("[data-testid=redraw-open]")
    try:
        page.wait_for_function(
            "() => parseFloat(getComputedStyle(document.querySelector('[data-testid=diagram-card] .redraw-trigger')).opacity) > 0.9",
            timeout=1000,
        )
    except Exception:
        page.screenshot(path=str(run_dir / f"defect-focus-hidden-{browser_name}.png"))
        opacity = trigger.evaluate("el => getComputedStyle(el.closest('.redraw-trigger')).opacity")
        raise AssertionError(f"icon stayed hidden on focus: opacity={opacity}")
    page.keyboard.press("Enter")
    page.locator("[data-testid=redraw-mistake]").wait_for(timeout=T)

    if browser_name == "chromium":
        def reopen_menu():
            card.scroll_into_view_if_needed()
            if page.locator("[data-testid=redraw-mistake]").count() == 0:
                trigger.focus()
                page.keyboard.press("Enter")
                page.locator("[data-testid=redraw-mistake]").wait_for(timeout=T)

        snap_matrix(page, run_dir, "t1-menu", before_snap=reopen_menu)
        reopen_menu()

    # Choose "Has a mistake" via keyboard (second menu item).
    page.keyboard.press("ArrowDown")
    focused_on(page, "a.dataset.testid === 'redraw-mistake'")
    page.keyboard.press("Enter")

    # New drawing appears.
    page.wait_for_function(
        "() => document.querySelector('[data-testid=diagram-card]')?.textContent?.includes('Fixed diagram')",
        timeout=T,
    )
    assert card.locator("svg circle").count() == 1
    toggle = card.locator("[data-testid=redraw-toggle]")
    assert toggle.inner_text().strip() == "Earlier drawing"

    if browser_name == "chromium":
        snap_matrix(page, run_dir, "t1-new", before_snap=lambda: card.scroll_into_view_if_needed())

    # Toggle to earlier drawing: first diagram returns and the redraw icon is hidden there.
    toggle.click()
    assert "First diagram" in card.inner_text()
    assert card.locator("svg rect").count() == 1
    assert card.locator("[data-testid=redraw-open]").count() == 0
    assert toggle.inner_text().strip() == "New drawing"

    # Toggle back to new drawing.
    toggle.click()
    assert "Fixed diagram" in card.inner_text()
    assert card.locator("svg circle").count() == 1
    assert card.locator("[data-testid=redraw-open]").count() == 1

    # Reload the page: the new drawing is still shown from storage.
    page.wait_for_function("() => !(window.__ATLAS_INFLIGHT__ > 0)", timeout=T)
    page.reload(wait_until="load")
    page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=T)
    reloaded_card = page.locator("[data-testid=diagram-card]").last
    reloaded_card.wait_for(timeout=T)
    assert "Fixed diagram" in reloaded_card.inner_text()
    assert reloaded_card.locator("svg circle").count() == 1
    assert reloaded_card.locator("[data-testid=redraw-toggle]").inner_text().strip() == "Earlier drawing"

    dump(page, run_dir, "redraw-toggle-reload")
    guard.check("redraw toggle reload")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_redraw_slow_stop_keeps_old_and_returns_focus(launch, host, open_model, run_dir, browser_name):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    open_sine(page)

    model.script(
        {"text": f"Diagram:\n\n{visual_fence(FIRST_SVG)}", "chunks": 4},
        {"text": json.dumps(FIXED_SVG), "chunks": 50, "delay_ms": 200},
    )
    ask(page, "Draw a box.")
    reply = wait_done(page)
    card = reply.locator("[data-testid=diagram-card]")
    card.wait_for(timeout=T)

    tab_to_redraw_icon(page, card)
    page.keyboard.press("Enter")
    page.locator("[data-testid=redraw-wrong]").wait_for(timeout=T)
    page.keyboard.press("Enter")

    # Busy text and Stop appear; focus moves to Stop.
    card.locator("[data-testid=redraw-busy]").wait_for(timeout=T)
    assert card.locator("[data-testid=redraw-busy]").inner_text().strip() == "Drawing…"
    card.locator("[data-testid=redraw-stop]").wait_for(timeout=T)
    focused_on(page, "a.dataset.testid === 'redraw-stop'")

    # Press Stop with keyboard: old drawing stays, no failure text, focus returns to icon.
    page.keyboard.press("Enter")
    card.locator("[data-testid=redraw-open]").wait_for(timeout=T)
    focused_on(page, "a.dataset.testid === 'redraw-open'")
    assert "First diagram" in card.inner_text()
    assert card.locator("svg rect").count() == 1
    assert card.locator("[data-testid=redraw-failed]").count() == 0

    dump(page, run_dir, "redraw-stop")
    guard.check("redraw stop")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_redraw_rubbish_shows_failure_and_keeps_old(launch, host, open_model, run_dir, browser_name):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    open_sine(page)

    model.script(
        {"text": f"Diagram:\n\n{visual_fence(FIRST_SVG)}", "chunks": 4},
        {"text": "this is definitely not a valid visual block!", "chunks": 2},
    )
    ask(page, "Draw a box.")
    reply = wait_done(page)
    card = reply.locator("[data-testid=diagram-card]")
    card.wait_for(timeout=T)

    card.locator("[data-testid=redraw-open]").click(force=True)
    page.locator("[data-testid=redraw-wrong]").click()

    failed = card.locator("[data-testid=redraw-failed]")
    failed.wait_for(timeout=T)
    assert "could not be drawn again" in failed.inner_text().lower()
    assert "First diagram" in card.inner_text()
    assert card.locator("svg rect").count() == 1
    assert card.locator("[data-testid=redraw-toggle]").count() == 0

    dump(page, run_dir, "redraw-failed")
    guard.check("redraw failed")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_diagram_lint_grows_viewbox_and_flags_overlap(launch, host, open_model, run_dir, browser_name):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    open_sine(page)

    body = (
        f"Crowded:\n\n{visual_fence(BAD_LINT_SVG)}\n\n"
        f"Clean:\n\n{visual_fence(CLEAN_LINT_SVG)}"
    )
    model.script({"text": body, "chunks": 8})
    ask(page, "Show two diagrams.")
    reply = wait_done(page)
    cards = reply.locator("[data-testid=diagram-card]")
    page.wait_for_function("() => document.querySelectorAll('[data-testid=diagram-card]').length === 2", timeout=T)

    bad_card = cards.nth(0)
    clean_card = cards.nth(1)

    # Wait for post-render lint on the crowded diagram.
    lint_row = bad_card.locator("[data-testid=diagram-lint]")
    lint_row.wait_for(timeout=T)
    assert "Some labels overlap." in lint_row.inner_text()
    # 14 px text in a drawing that has room to grow is not small.
    assert "too small" not in lint_row.inner_text()
    assert bad_card.locator("[data-testid=diagram-lint-redraw]").is_visible()

    # The clipped label forced the viewBox width to grow past its original 200.
    bad_vb = bad_card.locator("svg").first.get_attribute("viewBox")
    assert bad_vb is not None
    parts = [float(x) for x in bad_vb.split()]
    assert len(parts) == 4 and parts[2] > 200.0, f"expected enlarged viewBox width > 200, got {bad_vb!r}"

    # The clean diagram kept its original viewBox and shows no lint warning.
    clean_vb = clean_card.locator("svg").first.get_attribute("viewBox")
    assert clean_vb == "0 0 240 120", f"clean diagram viewBox changed unexpectedly: {clean_vb!r}"
    assert clean_card.locator("[data-testid=diagram-lint]").count() == 0

    if browser_name == "chromium":
        snap_matrix(page, run_dir, "t4-lint", before_snap=lambda: bad_card.scroll_into_view_if_needed())

    # Another question does not build the drawing again (it would blink and jump).
    page.evaluate("() => document.querySelectorAll('[data-testid=diagram-card] svg[role=img]').forEach((n) => (n.dataset.same = '1'))")
    model.script({"text": "Fine.", "chunks": 2})
    ask(page, "Thanks.")
    page.wait_for_function("() => document.querySelectorAll('[data-testid=tutor-reply][data-state=done]').length >= 2", timeout=T)
    assert page.locator("[data-testid=diagram-card] svg[role=img][data-same='1']").count() == 2
    assert page.locator("[data-testid=diagram-lint]").count() == 1

    dump(page, run_dir, "diagram-lint")
    guard.check("diagram lint")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_lost_drawing_again_replaces_failed_line(launch, host, open_model, run_dir, browser_name):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    open_sine(page)

    model.script(
        {"text": f"Here was a diagram:\n\n{visual_fence(BROKEN_SVG)}\n\nEnd.", "chunks": 6},
        {"text": json.dumps(RECOVERED_SVG), "chunks": 4},
    )
    ask(page, "Draw something.")
    reply = wait_done(page)

    failed_visual = reply.locator("[data-testid=visual-failed]")
    failed_visual.wait_for(timeout=T)
    again = failed_visual.locator("[data-testid=visual-again]")
    assert again.is_visible()
    assert again.inner_text().strip() == "Draw it again"

    again.click()
    card = reply.locator("[data-testid=diagram-card]")
    card.wait_for(timeout=T)
    assert "Recovered diagram" in card.inner_text()
    assert card.locator("svg circle").count() == 1
    assert reply.locator("[data-testid=visual-failed]").count() == 0
    assert card.locator("[data-testid=redraw-toggle]").count() == 0

    dump(page, run_dir, "lost-drawing")
    guard.check("lost drawing")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_no_redraw_icon_while_streaming_or_on_scene_card(launch, host, open_model, run_dir, browser_name):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    open_sine(page)

    body = (
        f"Look at the wheel:\n\n{visual_fence(SCENE_UPDATE)}\n\n"
        f"And this diagram:\n\n{visual_fence(FIRST_SVG)}\n\n"
        + ("More explanation follows slowly. " * 12)
    )
    model.script({"text": body, "chunks": 35, "delay_ms": 100})
    ask(page, "Move the wheel and draw a diagram.")

    streaming = page.locator("[data-testid=tutor-reply][data-state=streaming]").last
    streaming.wait_for(timeout=T)
    # Wait until the diagram card is already mounted during streaming.
    streaming.locator("[data-testid=diagram-card]").wait_for(timeout=T)
    assert streaming.locator("[data-testid=redraw-open]").count() == 0, "redraw icon appeared while streaming"

    # Once done, the diagram card gets the icon, while the scene card has none.
    done = wait_done(page)
    assert done.locator("[data-testid=diagram-card] [data-testid=redraw-open]").count() == 1
    scene_cards = done.locator("[data-testid=scene-card], [data-testid=scene-reopen]")
    assert scene_cards.count() >= 1
    assert scene_cards.locator("[data-testid=redraw-open]").count() == 0

    dump(page, run_dir, "streaming-and-scene")
    guard.check("streaming and scene")
    ctx.close()

"""Ctrl+K message search (V6): typing a word from an old reply of a long topic finds it
and pressing Enter opens the topic with that message in view, at 1440 and 393 px."""

from __future__ import annotations

import json
import urllib.request

import pytest
from mvp2_support import ALL, T, VIEWPORTS, open_desktop, settle, shot

THREAD_ID = "t-long-search"
THREAD_TITLE = "Orbital mechanics"
TARGET_MSG_ID = "m-long-001"
NEEDLE = "periastron"

FILLER = (
    "Every closed orbit around a central mass sweeps out equal areas in equal intervals of time. "
    "When the radius decreases, the tangential speed grows so that angular momentum stays constant "
    "across the entire trajectory.\n\n"
    "Keeping energy and angular momentum together gives the shape of the path without integrating "
    "each instant separately."
)


def _invoke(url: str, cmd: str, request: dict) -> dict:
    body = json.dumps({"request": request}).encode("utf-8")
    req = urllib.request.Request(
        f"{url}/invoke/{cmd}",
        data=body,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=10) as res:
        payload = json.loads(res.read().decode("utf-8"))
    assert "ok" in payload, f"{cmd} failed: {payload}"
    return payload["ok"]


def _seed_long_topic(host) -> None:
    _invoke(
        host.origin,
        "thread_create",
        {
            "id": THREAD_ID,
            "subject": "physics",
            "title": THREAD_TITLE,
            "kind": "own",
            "topic": None,
        },
    )
    for turn in range(14):
        _invoke(
            host.origin,
            "message_append",
            {
                "id": f"m-long-q-{turn:03d}",
                "thread_id": THREAD_ID,
                "kind": "learner",
                "body": f"Question {turn + 1}: how does orbital speed change along the path?",
                "attachment": None,
                "status": "complete",
            },
        )
        msg_id = TARGET_MSG_ID if turn == 0 else f"m-long-a-{turn:03d}"
        body = (
            f"At the {NEEDLE} point the orbiting body reaches its closest approach and highest speed.\n\n{FILLER}"
            if turn == 0
            else f"Turn {turn + 1}. {FILLER}"
        )
        _invoke(
            host.origin,
            "message_append",
            {
                "id": msg_id,
                "thread_id": THREAD_ID,
                "kind": "tutor",
                "body": body,
                "attachment": {"model_label": "Fixture model"},
                "status": "complete",
            },
        )


IN_VIEW_JS = """(msgId) => {
  const el = document.querySelector(`[data-message-id="${msgId}"]`)
  const feed = document.querySelector('[data-testid=lesson-feed]')
  if (!el || !feed) return false
  const r = el.getBoundingClientRect()
  const f = feed.getBoundingClientRect()
  return r.height > 0 && r.top >= f.top - 4 && r.top < f.top + 120 && r.bottom > f.top
}"""


@pytest.mark.parametrize("viewport", VIEWPORTS)
@pytest.mark.parametrize("browser_name", ALL)
def test_palette_finds_old_reply_and_scrolls_it_into_view(launch, host, run_dir, browser_name, viewport):
    _seed_long_topic(host)
    tag = f"{browser_name}-{viewport[0]}"
    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=viewport)

    # Open Ctrl+K from Start, search for a word from the oldest reply, and press Enter.
    page.keyboard.press("Control+k")
    field = page.locator("[data-palette] input[role=combobox]")
    field.wait_for(timeout=T)
    field.fill(NEEDLE)

    row = page.locator(f'[data-testid=search-result][data-key="message-{THREAD_ID}-{TARGET_MSG_ID}"]')
    row.wait_for(timeout=T)
    row_text = row.inner_text()
    assert THREAD_TITLE in row_text and NEEDLE in row_text.lower(), row_text
    shot(page, run_dir, f"message-search-palette-{tag}")

    page.keyboard.press("Enter")
    page.locator(f'[data-message-id="{TARGET_MSG_ID}"]').wait_for(timeout=T)
    page.wait_for_function(IN_VIEW_JS, arg=TARGET_MSG_ID, timeout=T)
    shot(page, run_dir, f"message-search-{tag}")

    # Scroll to the bottom of the same already-open thread and jump back via Ctrl+K.
    page.evaluate(
        """() => {
          const feed = document.querySelector('[data-testid=lesson-feed]')
          if (feed) feed.scrollTop = feed.scrollHeight
        }"""
    )
    assert not page.evaluate(IN_VIEW_JS, TARGET_MSG_ID)

    page.keyboard.press("Control+k")
    field.wait_for(timeout=T)
    field.fill(NEEDLE)
    row.wait_for(timeout=T)
    page.keyboard.press("Enter")
    page.wait_for_function(IN_VIEW_JS, arg=TARGET_MSG_ID, timeout=T)

    # The found message is gone when its topic opens: the conversation opens at its end, not at its top.
    page.goto(f"{host.origin}/?route=lesson", wait_until="load")
    page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=T)
    page.route("**/invoke/message_search", lambda r: r.fulfill(json={"ok": [{"thread_id": THREAD_ID, "message_id": "m-gone", "snippet": NEEDLE}]}))
    page.keyboard.press("Control+k")
    field.wait_for(timeout=T)
    field.fill(NEEDLE)
    page.locator('[data-key$="m-gone"]').wait_for(timeout=T)
    page.keyboard.press("Enter")
    page.wait_for_function(
        """() => {
          const f = document.querySelector('[data-testid=lesson-feed]')
          return f && f.scrollHeight > f.clientHeight * 2 && f.scrollTop + f.clientHeight > f.scrollHeight - 40
        }""",
        timeout=T,
    )

    settle(page)
    guard.check("palette message search")
    ctx.close()


# A label below the drawing's edge: the view box grows once the fonts are there, and with it the height.
GROWING = {
    "kind": "svg",
    "title": "Orbit",
    "svg": "<svg viewBox='0 0 300 60'><rect x='5' y='5' width='290' height='50' fill='none' stroke='currentColor'/>"
    "<text x='20' y='150' font-size='16'>Below the edge</text></svg>",
}


@pytest.mark.parametrize("viewport", VIEWPORTS)
@pytest.mark.parametrize("browser_name", ALL)
def test_found_message_stays_while_drawings_above_it_grow(launch, host, run_dir, browser_name, viewport):
    """From one open topic to another; late drawings do not push the message away."""
    _seed_long_topic(host)
    _invoke(host.origin, "thread_create", {"id": "t-drawn", "subject": "physics", "title": "Drawn orbits", "kind": "own", "topic": None})
    for n in range(12):
        text = f"The word is syzygy.\n\n{FILLER}" if n == 8 else f"Drawing {n}.\n\n{FILLER}"
        attachment = {"model_label": "Fixture model"}
        if n < 8:
            attachment["visuals"] = [{"at": len(text), "block": GROWING}]
        _invoke(
            host.origin,
            "message_append",
            {"id": f"m-drawn-{n:03d}", "thread_id": "t-drawn", "kind": "tutor", "body": text, "attachment": attachment, "status": "complete"},
        )
    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=viewport)

    def jump(word: str, message: str):
        page.keyboard.press("Control+k")
        page.locator("[data-palette] input[role=combobox]").fill(word)
        page.locator(f'[data-testid=search-result][data-key$="{message}"]').wait_for(timeout=T)
        page.keyboard.press("Enter")
        page.wait_for_function(IN_VIEW_JS, arg=message, timeout=T)

    jump(NEEDLE, TARGET_MSG_ID)
    jump("syzygy", "m-drawn-008")
    page.wait_for_function(
        """() => {
          const all = [...document.querySelectorAll('[data-testid=diagram-card] svg[viewBox]')]
          const drawn = all.filter((s) => s.textContent.includes('Below the edge'))
          return drawn.length === 8 && drawn.every((s) => Number(s.getAttribute('viewBox').split(' ')[3]) > 60)
        }""",
        timeout=T,
    )
    settle(page)
    assert page.evaluate(IN_VIEW_JS, "m-drawn-008")
    shot(page, run_dir, f"message-search-drawn-{browser_name}-{viewport[0]}")

    # The learner scrolls: the message is let go.
    page.evaluate("() => (document.querySelector('[data-testid=lesson-feed]').scrollTop = 0)")
    settle(page)
    assert page.evaluate("() => document.querySelector('[data-testid=lesson-feed]').scrollTop") == 0
    guard.check("palette message search, drawings")
    ctx.close()

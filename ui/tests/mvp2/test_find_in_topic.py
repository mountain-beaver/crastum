"""Find in topic (V7, variant C): Ctrl/Cmd+F and topic menu, question list, phrase search,
Enter / Shift+Enter navigation, Escape scroll/focus restore, Cross stay, Escape priority during
streaming, Notes 'Find in conversation', growing drawings hold, 200-message speed in Chromium,
and dark/light screenshots with zero horizontal overflow at 1440x900 and 393x852."""

from __future__ import annotations

import json
import urllib.request

import pytest
from mvp2_support import ALL, T, VIEWPORTS, connect_model, open_desktop, settle, shot, wait_done
from test_ask import start_topic

THREAD_ID = "t-find-topic"
THREAD_TITLE = "How wings make lift"

FILLER = (
    "Air pushed downward by the curved wing produces an upward reaction. "
    "When the angle of attack increases smoothly, the flow stays attached across the upper surface "
    "and generates steady aerodynamic support.\n\n"
    "Keeping speed and air density together shows how the force scales across different flight regimes."
)

GROWING = {
    "kind": "svg",
    "title": "Airfoil",
    "svg": "<svg viewBox='0 0 300 60'><rect x='5' y='5' width='290' height='50' fill='none' stroke='currentColor'/>"
    "<text x='20' y='150' font-size='16'>Below the edge</text></svg>",
}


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


def _seed_topic(host, thread_id: str = THREAD_ID, turns: int = 12) -> None:
    _invoke(
        host.origin,
        "thread_create",
        {
            "id": thread_id,
            "subject": "physics",
            "title": THREAD_TITLE,
            "kind": "own",
            "topic": None,
        },
    )
    for turn in range(turns):
        q_body = (
            f"Question {turn + 1}: how does lifting force change with airspeed?"
            if turn % 3 == 0
            else f"Question {turn + 1}: what happens to the airflow on turn {turn + 1}?"
        )
        _invoke(
            host.origin,
            "message_append",
            {
                "id": f"m-find-q-{turn:03d}",
                "thread_id": thread_id,
                "kind": "learner",
                "body": q_body,
                "attachment": None,
                "status": "complete",
            },
        )
        if turn == 0:
            a_body = f"At the **periastron** point the speed peaks and **lifting force** rises sharply.\n\n{FILLER}"
        elif turn == 4:
            a_body = f"The **lifting force** grows with the square of speed; ёлка matches елка.\n\n{FILLER}"
        elif turn == turns - 1:
            a_body = f"Finally, flaps boost lifting force at low landing speed.\n\n{FILLER}"
        else:
            a_body = f"Turn {turn + 1}. {FILLER}"
        _invoke(
            host.origin,
            "message_append",
            {
                "id": f"m-find-a-{turn:03d}",
                "thread_id": thread_id,
                "kind": "tutor",
                "body": a_body,
                "attachment": {"model_label": "Fixture model"},
                "status": "complete",
            },
        )


def _open_topic(page, host, thread_id: str = THREAD_ID) -> None:
    settle(page)
    page.goto(f"{host.origin}/?route=lesson&thread={thread_id}", wait_until="load")
    page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=T)
    page.locator("[data-testid=lesson-feed]").wait_for(timeout=T)
    page.locator("[data-testid=lesson-log] [data-message-id]").first.wait_for(timeout=T)


MSG_IN_VIEW_JS = """(msgId) => {
  const el = document.querySelector(`[data-message-id="${msgId}"]`)
  const feed = document.querySelector('[data-testid=lesson-feed]')
  if (!el || !feed) return false
  const r = el.getBoundingClientRect()
  const f = feed.getBoundingClientRect()
  return r.height > 0 && r.bottom > f.top + 4 && r.top < f.bottom - 4
}"""


@pytest.mark.parametrize("viewport", VIEWPORTS)
@pytest.mark.parametrize("browser_name", ALL)
def test_find_in_topic_flow(launch, host, run_dir, browser_name, viewport):
    _seed_topic(host)
    tag = f"{browser_name}-{viewport[0]}"
    narrow = viewport[0] < 650
    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=viewport)
    _open_topic(page, host)
    settle(page)

    # 1. Open from topic menu: "Find in topic" is first of the conversation items.
    page.locator("[data-testid=lesson-menu]").click()
    find_item = page.locator("[data-testid=find]")
    find_item.wait_for(timeout=T)
    find_item.click()

    panel = page.locator("[data-testid=find-panel]")
    panel.wait_for(timeout=T)
    inp = page.locator("[data-testid=find-input]")
    page.wait_for_function("() => document.activeElement?.dataset.testid === 'find-input'", timeout=T)
    assert not page.locator("[data-testid=header-title]").is_visible()
    assert not page.locator("[data-testid=lesson-menu]").is_visible()

    # Empty field shows numbered learner questions with aria-current on the active one.
    q_rows = page.locator("[data-testid=find-question]")
    assert q_rows.count() == 12
    assert page.locator('[data-testid=find-question][aria-current="true"]').count() == 1
    shot(page, run_dir, f"find-empty-dark-{tag}")

    # Choosing question #1 jumps to it and closes Find.
    q_rows.first.click()
    panel.wait_for(state="hidden", timeout=T)
    page.wait_for_function(MSG_IN_VIEW_JS, arg="m-find-q-000", timeout=T)

    # 2. Scroll to bottom, focus composer, open by Ctrl+F.
    page.evaluate(
        """() => {
          const f = document.querySelector('[data-testid=lesson-feed]')
          if (f) f.scrollTop = f.scrollHeight
        }"""
    )
    page.locator("[data-testid=composer-input]").focus()
    scroll_before = page.evaluate("() => document.querySelector('[data-testid=lesson-feed]').scrollTop")

    page.keyboard.press("Control+f")
    panel.wait_for(timeout=T)
    page.wait_for_function("() => document.activeElement?.dataset.testid === 'find-input'", timeout=T)

    # Type a phrase that crosses inline bold; conversation does not move while list is open.
    inp.fill("lifting force")
    count = page.locator("[data-testid=find-count]")
    count.wait_for(timeout=T)
    page.wait_for_function(
        "() => /^\\d+ \\/ \\d+$/.test((document.querySelector('[data-testid=find-count]')?.textContent || '').trim())",
        timeout=T,
    )
    first_counter = count.inner_text().strip()
    total = int(first_counter.split("/")[1].strip())
    assert total >= 5, first_counter
    assert page.locator("[data-testid=find-hit] mark").count() == total
    scroll_while_open = page.evaluate("() => document.querySelector('[data-testid=lesson-feed]').scrollTop")
    assert abs(scroll_while_open - scroll_before) < 4
    shot(page, run_dir, f"find-typed-dark-{tag}")

    # Ctrl+F while open selects the text in the field.
    page.keyboard.press("Control+f")
    assert page.evaluate(
        """() => {
          const el = document.querySelector('[data-testid=find-input]')
          return el && el.selectionStart === 0 && el.selectionEnd === el.value.length
        }"""
    )

    # Enter folds the list and jumps to the current match; Enter / Shift+Enter walk round ends with focus kept.
    page.keyboard.press("Enter")
    assert panel.get_attribute("data-folded") == "true"
    assert page.locator("[data-testid=find-list]").count() == 0
    assert page.evaluate("() => document.activeElement?.dataset.testid === 'find-input'")
    cur_after_first = int(count.inner_text().strip().split("/")[0].strip())

    page.keyboard.press("Enter")
    cur_after_next = int(count.inner_text().strip().split("/")[0].strip())
    assert cur_after_next == (cur_after_first % total) + 1
    assert page.evaluate("() => document.activeElement?.dataset.testid === 'find-input'")

    page.keyboard.press("Shift+Enter")
    cur_after_prev = int(count.inner_text().strip().split("/")[0].strip())
    assert cur_after_prev == cur_after_first
    assert page.evaluate("() => document.activeElement?.dataset.testid === 'find-input'")
    shot(page, run_dir, f"find-walk-dark-{tag}")

    # Light theme screenshots (walking, typed, nothing-found, empty) + dark nothing-found.
    page.evaluate("() => (document.documentElement.dataset.theme = 'light')")
    shot(page, run_dir, f"find-walk-light-{tag}")

    inp.click()
    assert panel.get_attribute("data-folded") == "false"
    shot(page, run_dir, f"find-typed-light-{tag}")

    inp.fill("zzznotfound")
    page.locator("[data-testid=find-none]").wait_for(timeout=T)
    assert count.inner_text().strip() == "0"
    assert page.locator("[data-testid=find-prev]").count() == 0
    assert page.locator("[data-testid=find-next]").count() == 0
    shot(page, run_dir, f"find-none-light-{tag}")

    inp.fill("")
    page.locator("[data-testid=find-question]").first.wait_for(timeout=T)
    shot(page, run_dir, f"find-empty-light-{tag}")

    page.evaluate("() => (document.documentElement.dataset.theme = 'dark')")
    inp.fill("zzznotfound")
    page.locator("[data-testid=find-none]").wait_for(timeout=T)
    shot(page, run_dir, f"find-none-dark-{tag}")

    # 3. Esc closes and restores pre-open scroll position and focus.
    page.keyboard.press("Escape")
    panel.wait_for(state="hidden", timeout=T)
    scroll_after_esc = page.evaluate("() => document.querySelector('[data-testid=lesson-feed]').scrollTop")
    assert abs(scroll_after_esc - scroll_before) < 4
    page.wait_for_function("() => document.activeElement?.dataset.testid === 'composer-input'", timeout=T)

    # 4. Cross closes, stays at the found place, and focuses the found message.
    page.keyboard.press("Control+f")
    panel.wait_for(timeout=T)
    inp.fill("periastron")
    page.locator("[data-testid=find-hit]").first.wait_for(timeout=T)
    page.keyboard.press("Enter")
    page.wait_for_function(MSG_IN_VIEW_JS, arg="m-find-a-000", timeout=T)
    page.locator("[data-testid=find-close]").click()
    panel.wait_for(state="hidden", timeout=T)
    assert page.evaluate(MSG_IN_VIEW_JS, "m-find-a-000")
    page.wait_for_function(
        "() => document.activeElement?.dataset.messageId === 'm-find-a-000'",
        timeout=T,
    )

    # 5. Notes "Find in conversation" cleans Markdown lines and jumps to the first match.
    page.locator("[data-testid=open-notes]").click()
    notes_input = page.locator("[data-testid=notes-input]")
    notes_input.wait_for(timeout=T)
    notes_find = page.locator("[data-testid=notes-find]")

    notes_input.fill("x")
    assert notes_find.is_disabled()

    # Markdown line from a saved reply: headings and bold markers are stripped before searching.
    notes_input.fill("First line\n## At the **periastron** point")
    assert notes_find.is_enabled()
    notes_find.click()

    if narrow:
        page.wait_for_function(
            "() => document.querySelector('[data-testid=notes-panel]')?.dataset.state === 'closed'",
            timeout=T,
        )
    panel.wait_for(timeout=T)
    assert inp.input_value() == "At the periastron point"
    assert count.inner_text().strip() == "1 / 1"
    page.wait_for_function(MSG_IN_VIEW_JS, arg="m-find-a-000", timeout=T)
    page.keyboard.press("Escape")
    panel.wait_for(state="hidden", timeout=T)

    # Rewritten note line that matches nothing opens Find showing "Nothing found".
    if narrow:
        page.locator("[data-testid=open-notes]").click()
        notes_input.wait_for(timeout=T)
    notes_input.fill("Completely rewritten note phrase")
    notes_find.click()
    panel.wait_for(timeout=T)
    page.locator("[data-testid=find-none]").wait_for(timeout=T)
    assert count.inner_text().strip() == "0"
    page.keyboard.press("Escape")
    panel.wait_for(state="hidden", timeout=T)

    settle(page)
    guard.check("find in topic flow")
    ctx.close()


@pytest.mark.parametrize("viewport", VIEWPORTS)
@pytest.mark.parametrize("browser_name", ALL)
def test_escape_during_streaming_closes_find_not_reply(launch, host, open_model, browser_name, viewport):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=viewport)
    connect_model(page, model)
    model.script({"text": "Airfoil camber bends the airstream downward to create lift.", "chunks": 3})
    start_topic(page, "How does camber create lift?")
    wait_done(page, count=1)

    # Start a slow streaming second reply.
    model.script(
        {
            "text": "As speed doubles, dynamic pressure quadruples and lift grows fourfold across the span.",
            "chunks": 35,
            "delay_ms": 80,
        }
    )
    composer = page.locator("[data-testid=composer-input]")
    composer.fill("What about airspeed?")
    composer.press("Enter")
    page.locator("[data-testid=tutor-reply][data-state=streaming]").wait_for(timeout=T)

    # Open Find, fold the list, move focus into the conversation, and press Escape:
    # closes Find without stopping the streaming reply.
    page.keyboard.press("Control+f")
    panel = page.locator("[data-testid=find-panel]")
    panel.wait_for(timeout=T)
    page.locator("[data-testid=find-input]").fill("camber")
    page.locator("[data-testid=find-hit]").first.wait_for(timeout=T)
    page.keyboard.press("Enter")
    page.locator("[data-testid=reply-text]").first.click()
    page.keyboard.press("Escape")
    panel.wait_for(state="hidden", timeout=T)

    # The streaming reply was not interrupted and finishes normally.
    wait_done(page, count=2)
    assert page.locator("[data-testid=tutor-reply][data-state=interrupted]").count() == 0
    settle(page)
    guard.check("escape during streaming")
    ctx.close()


@pytest.mark.parametrize("viewport", VIEWPORTS)
@pytest.mark.parametrize("browser_name", ALL)
def test_find_match_stays_under_growing_drawings(launch, host, browser_name, viewport):
    _invoke(
        host.origin,
        "thread_create",
        {"id": "t-find-drawn", "subject": "physics", "title": "Drawn lift", "kind": "own", "topic": None},
    )
    for n in range(12):
        text = f"The rare word is syzygy here.\n\n{FILLER}" if n == 8 else f"Drawing {n}.\n\n{FILLER}"
        attachment = {"model_label": "Fixture model"}
        if n < 8:
            attachment["visuals"] = [{"at": len(text), "block": GROWING}]
        _invoke(
            host.origin,
            "message_append",
            {
                "id": f"m-fdr-{n:03d}",
                "thread_id": "t-find-drawn",
                "kind": "tutor",
                "body": text,
                "attachment": attachment,
                "status": "complete",
            },
        )

    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=viewport)
    _open_topic(page, host, "t-find-drawn")
    page.keyboard.press("Control+f")
    page.locator("[data-testid=find-input]").fill("syzygy")
    page.locator("[data-testid=find-hit]").first.wait_for(timeout=T)
    page.keyboard.press("Enter")

    page.wait_for_function(
        """() => {
          const all = [...document.querySelectorAll('[data-testid=diagram-card] svg[viewBox]')]
          const drawn = all.filter((s) => s.textContent.includes('Below the edge'))
          return drawn.length === 8 && drawn.every((s) => Number(s.getAttribute('viewBox').split(' ')[3]) > 60)
        }""",
        timeout=T,
    )
    settle(page)
    assert page.evaluate(MSG_IN_VIEW_JS, "m-fdr-008")
    guard.check("find match stays under growing drawings")
    ctx.close()


def test_find_speed_200_messages_chromium(launch, host, run_dir):
    _seed_topic(host, thread_id="t-find-200", turns=100)
    ctx, page, guard = open_desktop(launch("chromium"), host, viewport=(1440, 900))
    _open_topic(page, host, "t-find-200")
    settle(page)

    page.keyboard.press("Control+f")
    page.locator("[data-testid=find-panel]").wait_for(timeout=T)
    assert page.locator("[data-testid=lesson-log] [data-message-id]").count() == 200

    # From the key to the painted list; "th" and "e " are everywhere.
    # The median of five openings, as other tests load the machine.
    script = """async () => {
          const inp = document.querySelector('[data-testid=find-input]')
          const frame = () => new Promise((r) => requestAnimationFrame(() => setTimeout(r)))
          const out = []
          for (const val of ['th', 'the', 'e ', 'li', 'lif', 'lift', 'lifting f']) {
            await frame()
            const t0 = performance.now()
            inp.value = val
            inp.dispatchEvent(new Event('input', { bubbles: true }))
            await Promise.resolve()
            await new Promise((r) => setTimeout(r))
            document.querySelector('[data-testid=find-panel]').getBoundingClientRect()
            out.push(performance.now() - t0)
          }
          return out
        }"""
    rounds = []
    for _ in range(5):
        rounds.append(page.evaluate(script))
        assert page.locator("[data-testid=find-hit]").count() <= 100
        page.keyboard.press("Escape")
        page.locator("[data-testid=find-panel]").wait_for(state="hidden", timeout=T)
        page.keyboard.press("Control+f")
        page.locator("[data-testid=find-panel]").wait_for(timeout=T)
    timings = [sorted(at)[2] for at in zip(*rounds)]
    max_ms = max(timings)
    avg_ms = sum(timings) / len(timings)
    (run_dir / "speed.txt").write_text(
        f"200 messages search: avg={avg_ms:.2f}ms max={max_ms:.2f}ms samples={[round(x, 2) for x in timings]}\n"
        f"every opening: {[[round(x) for x in r] for r in rounds]}\n",
        encoding="utf-8",
    )
    assert max_ms < 50.0, f"search exceeded 50 ms budget: max={max_ms:.2f}ms ({timings})"
    # A later opening is not slower: the median hides growth, the better of the last two does not.
    late = min(max(r) for r in rounds[-2:])
    assert late < 50.0, f"later openings are slower: {rounds}"

    # The keyboard walks past the rows that are shown.
    field = page.locator("[data-testid=find-input]")
    field.fill("the")
    total = int(page.locator("[data-testid=find-count]").inner_text().split("/")[1])
    assert total > 150
    page.keyboard.press("ArrowDown")
    index = "() => Number(document.activeElement?.dataset.index ?? -1)"
    start = page.evaluate(index)
    assert start == int(page.locator("[data-testid=find-count]").inner_text().split("/")[0]) - 1
    for _ in range(120):
        page.keyboard.press("ArrowUp")
    page.wait_for_function(f"() => ({index})() === {start - 120}", timeout=T)
    page.keyboard.press("Escape")
    guard.check("find speed 200 messages")
    ctx.close()


HIGHLIGHTED = "() => typeof CSS !== 'undefined' && 'highlights' in CSS && (CSS.highlights.has('find') || CSS.highlights.has('now'))"
GAP = "() => { const f = document.querySelector('[data-testid=lesson-feed]'); return f.scrollHeight - f.clientHeight - f.scrollTop }"


@pytest.mark.parametrize("browser_name", ALL)
def test_find_during_a_reply(launch, host, open_model, browser_name):
    """Following goes on after Esc; a match near the end is not left; what was written later is found."""
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=(1440, 900))
    connect_model(page, model)
    model.script({"text": "Camber first. " + FILLER * 3, "chunks": 3})
    start_topic(page, "How does camber create lift?")
    wait_done(page, count=1)
    model.script({"text": "Opening remark. " + " ".join(f"Sentence {n} about the wing.\n\n" for n in range(60)) + "Finally the empennage.", "chunks": 60, "delay_ms": 90})
    composer = page.locator("[data-testid=composer-input]")
    composer.fill("And then?")
    composer.press("Enter")
    page.locator("[data-testid=tutor-reply][data-state=streaming]").wait_for(timeout=T)
    page.get_by_text("Sentence 14 about").wait_for(timeout=T)
    page.locator("[data-testid=lesson-menu]").click()
    page.locator("[data-testid=latest]").click()
    page.get_by_text("Sentence 18 about").wait_for(timeout=T)
    assert page.evaluate(GAP) < 60, "the view follows the reply before the search"

    # Nothing was chosen: Esc leaves the view following the reply.
    page.keyboard.press("Control+f")
    field = page.locator("[data-testid=find-input]")
    field.fill("empennage")
    page.locator("[data-testid=find-none]").wait_for(timeout=T)
    page.keyboard.press("Escape")
    page.get_by_text("Sentence 24 about").wait_for(timeout=T)
    assert page.evaluate(GAP) < 60
    assert not page.evaluate(HIGHLIGHTED)

    # A match on the last screen: the growing reply does not carry it away, and it stays the current one.
    page.keyboard.press("Control+f")
    field.fill("Sentence 23 about")
    page.locator("[data-testid=find-hit]").wait_for(timeout=T)
    page.keyboard.press("Enter")
    page.get_by_text("Sentence 45 about").wait_for(timeout=T)
    assert page.evaluate(GAP) > 200
    assert page.locator("[data-testid=find-count]").inner_text() == "1 / 1"
    box = page.get_by_text("Sentence 23 about").first.bounding_box()
    assert box and 52 < box["y"] < 700, box
    # Esc goes back to following the end.
    page.keyboard.press("Escape")
    wait_done(page, count=2)
    assert page.evaluate(GAP) < 60

    # Written after the first search was closed, in the same message.
    page.keyboard.press("Control+f")
    field.fill("empennage")
    page.locator("[data-testid=find-hit]").wait_for(timeout=T)
    guard.check("find during a reply")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_find_ends_with_its_topic_and_stays_under_dialogs(launch, host, browser_name):
    _seed_topic(host)
    _invoke(host.origin, "thread_create", {"id": "t-next", "subject": "physics", "title": "Next topic", "kind": "own", "topic": None})
    for n in range(8):
        _invoke(
            host.origin,
            "message_append",
            {"id": f"m-next-{n}", "thread_id": "t-next", "kind": "tutor", "body": f"Part {n}. {FILLER}", "attachment": {"model_label": "Fixture model"}, "status": "complete"},
        )
    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=(1440, 900))
    _open_topic(page, host)
    page.keyboard.press("Control+k")
    page.locator("[data-palette] input").wait_for(timeout=T)
    page.keyboard.press("Control+f")
    assert page.locator("[data-testid=find-panel]").count() == 0
    page.keyboard.press("Escape")
    page.locator("[data-palette] input").wait_for(state="hidden", timeout=T)

    page.keyboard.press("Control+f")
    page.locator("[data-testid=find-input]").fill("lifting force")
    page.locator("[data-testid=find-hit]").first.wait_for(timeout=T)
    page.keyboard.press("Enter")
    page.get_by_text("Next topic").first.click()
    page.locator('[data-message-id="m-next-7"]').wait_for(timeout=T)
    assert page.locator("[data-testid=find-panel]").count() == 0
    assert not page.evaluate(HIGHLIGHTED)
    settle(page)
    assert page.evaluate(GAP) < 3
    guard.check("find ends with its topic")
    ctx.close()


@pytest.mark.parametrize("width", [700, 928, 1200])
def test_find_leaves_the_window_buttons_free(launch, host, run_dir, width):
    _seed_topic(host)
    browser = launch("chromium")
    ctx, page, guard = open_desktop(browser, host, viewport=(width, 800))
    page.add_init_script("window.__CRASTUM_OWN_FRAME__ = true")
    _open_topic(page, host)
    page.keyboard.press("Control+f")
    page.locator("[data-testid=find-input]").fill("lifting force")
    page.locator("[data-testid=find-next]").wait_for(timeout=T)
    field = page.locator("[data-testid=find-panel] .top").bounding_box()
    buttons = page.locator("[data-testid=header] .frame button").first.bounding_box()
    assert field and buttons and field["x"] + field["width"] <= buttons["x"], (field, buttons)
    assert field["width"] > 300
    shot(page, run_dir, f"find-own-frame-{width}")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_escape_goes_back_to_the_middle_and_the_cross_to_the_visited_message(launch, host, browser_name):
    _seed_topic(host)
    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=(1440, 900))
    _open_topic(page, host)
    page.keyboard.press("Control+f")
    page.locator("[data-testid=find-question]").nth(6).click()
    page.wait_for_function(MSG_IN_VIEW_JS, arg="m-find-q-006", timeout=T)
    settle(page)
    top = "() => document.querySelector('[data-message-id=\"m-find-q-006\"]').getBoundingClientRect().top"
    before = page.evaluate(top)
    page.keyboard.press("Control+f")
    field = page.locator("[data-testid=find-input]")
    field.fill("periastron")
    page.locator("[data-testid=find-hit]").wait_for(timeout=T)
    page.keyboard.press("Enter")
    page.wait_for_function(MSG_IN_VIEW_JS, arg="m-find-a-000", timeout=T)
    assert not page.evaluate(MSG_IN_VIEW_JS, "m-find-q-006")
    page.keyboard.press("Escape")
    settle(page)
    assert abs(page.evaluate(top) - before) <= 2

    page.keyboard.press("Control+f")
    field.fill("periastron")
    page.locator("[data-testid=find-hit]").wait_for(timeout=T)
    page.keyboard.press("Enter")
    field.fill("flaps boost")
    page.locator("[data-testid=find-hit]").wait_for(timeout=T)
    page.locator("[data-testid=find-close]").click()
    page.wait_for_function("() => document.activeElement?.dataset.messageId === 'm-find-a-000'", timeout=T)
    guard.check("ways out of find")
    ctx.close()

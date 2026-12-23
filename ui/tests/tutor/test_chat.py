"""The unified conversation with the loopback fixture model: streaming, Stop and Retry,
rich Markdown with KaTeX, visuals and XSS sanitization, error cards with actions, a reload
mid-stream, and a sine `scene_update` that moves and folds the model card."""

from __future__ import annotations

import json
import re

import pytest
from conftest import dump, open_desktop
from test_tutor import ALL, T, add_provider, goto, open_sine


def wait_done(page, *, count: int = 1):
    page.wait_for_function(
        "n => document.querySelectorAll('[data-testid=tutor-reply][data-source=model][data-state=done]').length >= n",
        arg=count,
        timeout=T,
    )
    return page.locator("[data-testid=tutor-reply][data-source=model][data-state=done]").last


@pytest.mark.parametrize("browser_name", ALL)
def test_stop_keeps_partial_text_and_retry_does_not_store_the_question_twice(
    launch, host, open_model, run_dir, browser_name
):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None, label="Fixture model")
    question = "Какая разница между атомом и протоном?"
    model.script(
        {"text": "Это длинный ответ про атом и протон. " * 6, "chunks": 60, "delay_ms": 120},
        {"text": "Готово. Это короткий ответ.", "chunks": 4, "delay_ms": 10},
    )
    goto(page, host.origin, "start")
    page.locator("[data-testid=start-input]").fill(question)
    page.keyboard.press("Enter")
    page.locator("[data-testid=own-topic]").wait_for(timeout=T)
    thread_id = page.locator("[data-testid=shell]").get_attribute("data-thread")
    page.locator("[data-testid=tutor-reply][data-source=model][data-state=streaming]").last.wait_for(timeout=T)
    page.wait_for_function(
        "() => (document.querySelector('[data-testid=tutor-reply][data-state=streaming] [data-testid=reply-text]')?.textContent || '').length > 0",
        timeout=T,
    )
    stop = page.locator("[data-testid=composer-stop]")
    stop.wait_for(timeout=T)
    assert stop.is_visible()
    streaming_reply = page.locator("[data-testid=tutor-reply][data-state=streaming]").last
    partial = streaming_reply.locator("[data-testid=reply-text]").evaluate("e => e.textContent")
    assert partial.strip()
    stop.click()
    interrupted = page.locator("[data-testid=tutor-reply][data-source=model][data-state=interrupted]").last
    interrupted.wait_for(timeout=T)
    assert page.locator("[data-testid=tutor-reply][data-source=model][data-state=done]").count() == 0
    kept = interrupted.locator("[data-testid=reply-text]").evaluate("e => e.textContent")
    # textContent ends with the line break of the last block, so the ends are trimmed.
    assert kept.strip().startswith(partial.strip()), f"the streamed partial text did not stay: {partial!r} -> {kept!r}"
    error = interrupted.locator("[data-testid=chat-error][data-code=cancelled]")
    error.wait_for(timeout=T)
    retry = error.locator("[data-testid=chat-error-retry]")
    assert retry.is_visible()
    retry.click()
    done = wait_done(page)
    assert "Готово" in done.locator("[data-testid=reply-text]").inner_text()
    assert "Fixture model" in done.locator("[data-testid=reply-source]").inner_text()
    assert question in model.requests()[0]["user"]
    # Retry reuses the stored question: the thread holds it once.
    messages = page.evaluate(
        """async (thread_id) => {
          const deadline = Date.now() + 10000
          for (;;) {
            const d = await window.__TAURI_INTERNALS__.invoke('thread_open', { request: { thread_id } })
            if (d.messages.some(m => m.kind === 'tutor' && m.status === 'complete') || Date.now() > deadline) return d.messages
            await new Promise(r => setTimeout(r, 100))
          }
        }""",
        thread_id,
    )
    learner = [m for m in messages if m["kind"] == "learner"]
    assert len(learner) == 1 and learner[0]["body"] == question, learner
    assert page.locator("[data-testid=sent-message]").count() == 1
    dump(page, run_dir, "stopped-retried")
    guard.check("chat stop retry")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_rich_reply_renders_markdown_math_code_visuals_and_sanitizes_xss(
    launch, host, open_model, run_dir, browser_name
):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    plot = {"kind": "function_plot", "title": "y = x^2", "expr": "x^2", "x": [-2, 2]}
    svg = {
        "kind": "svg",
        "title": "Circle diagram",
        "svg": "<svg viewBox='0 0 120 60'><circle cx='60' cy='30' r='20' fill='none' stroke='currentColor'/></svg>",
    }
    text = "\n".join(
        [
            "Here is a table:",
            "",
            "| x | y |",
            "| - | - |",
            "| 1 | 2 |",
            "",
            "Inline math $a^2 + b^2 = c^2$ and a block:",
            "",
            "$$\\int_0^1 x^2 dx = \\frac{1}{3}$$",
            "",
            "```python",
            "print(2 + 2)",
            "```",
            "",
            "Unsafe bits: <img src=x onerror=\"window.__xss=1\"> <script>window.__xss=1</script> [click](javascript:window.__xss=1)",
            "",
            "```atlas-visual",
            json.dumps(plot),
            "```",
            "",
            "```atlas-visual",
            json.dumps(svg),
            "```",
            "",
            "Done.",
        ]
    )
    model.script({"text": text, "chunks": 80, "delay_ms": 10})
    open_sine(page)
    page.evaluate("window.__xss = undefined")
    page.locator("[data-testid=composer-input]").fill("Show me everything.")
    page.locator("[data-testid=composer-send]").click()
    done = wait_done(page)
    markdown_table = done.locator("table").first
    assert markdown_table.count() == 1
    assert "1" in markdown_table.inner_text() and "2" in markdown_table.inner_text()
    assert done.locator(".math-inline .katex").count() >= 1
    assert done.locator(".math-display .katex-display").count() >= 1
    code = done.locator(".code pre code")
    assert code.count() == 1 and "print(2 + 2)" in code.inner_text()
    plot_card = done.locator("[data-testid=plot-card]")
    plot_card.wait_for(timeout=T)
    assert plot_card.locator("svg").count() >= 1
    # The readout names the point under the keyboard cursor and moves with it.
    readout = plot_card.locator("[data-testid=plot-readout]")
    plot_card.locator("[data-testid=plot-cursor]").focus()
    page.wait_for_function("() => !!document.querySelector('[data-testid=plot-readout]')?.textContent.trim()", timeout=T)
    at_zero = readout.inner_text()
    assert re.search(r"x = 0\b", at_zero) and re.search(r"y = 0\b", at_zero), at_zero
    page.keyboard.press("ArrowRight")
    assert re.search(r"x = 0\.02\b", readout.inner_text()), readout.inner_text()
    diagram = done.locator("[data-testid=diagram-card]")
    diagram.wait_for(timeout=T)
    assert diagram.locator("svg circle").count() >= 1
    # The Info popover stays with its button while the feed moves, and Escape closes it.
    info_button = done.locator("[data-testid=message-info]")
    info_button.click()
    info = page.get_by_role("dialog", name="About this answer")
    info.wait_for(timeout=T)
    page.locator("[data-testid=lesson-feed]").evaluate("e => e.scrollBy(0, -40)")
    page.wait_for_timeout(200)
    assert info.is_visible(), "a scroll of the feed closed Info"
    ib, bb = info.bounding_box(), info_button.bounding_box()
    gap = max(ib["y"] - (bb["y"] + bb["height"]), bb["y"] - (ib["y"] + ib["height"]))
    assert 0 <= gap <= 12, (ib, bb)
    page.keyboard.press("Escape")
    info.wait_for(state="detached", timeout=T)
    assert "Circle diagram" in diagram.inner_text()
    # The same reply carried three XSS payloads; none became an element or ran.
    assert page.evaluate("window.__xss") is None
    assert done.locator("img, script, [onerror]").count() == 0
    assert page.locator("img[src='x']").count() == 0
    assert page.locator("a[href^='javascript']").count() == 0
    dump(page, run_dir, "rich")
    guard.check("chat rich reply")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_http_errors_show_code_and_actions_and_retry_recovers(
    launch, host, open_model, run_dir, browser_name
):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    open_sine(page)
    cases = [
        (401, "http_unauthorized", ["models", "retry", "offline"]),
        (429, "http_rate_limited", ["retry", "offline"]),
        (500, "http_server_error", ["retry", "offline"]),
    ]
    for status, code, actions in cases:
        model.script({"status": status})
        page.locator("[data-testid=composer-input]").fill(f"Tell me about status {status}.")
        page.locator("[data-testid=composer-send]").click()
        failed = page.locator(f"[data-testid=tutor-reply][data-state=failed][data-code={code}]").last
        failed.wait_for(timeout=T)
        error = failed.locator(f"[data-testid=chat-error][data-code={code}]")
        error.wait_for(timeout=T)
        got = error.locator("button[data-testid^=chat-error-]").evaluate_all(
            "els => els.map(e => e.dataset.testid.replace('chat-error-', ''))"
        )
        assert got == actions, (status, got)
        assert f"Code: {code}" in error.inner_text()
    model.script({"text": "Recovered after the errors.", "chunks": 3, "delay_ms": 10})
    page.locator("[data-testid=tutor-reply][data-code=http_server_error] [data-testid=chat-error-retry]").last.click()
    done = wait_done(page)
    assert "Recovered after the errors." in done.locator("[data-testid=reply-text]").inner_text()
    assert len(model.requests()) == 4
    dump(page, run_dir, "http-errors")
    guard.check("chat http errors")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_reload_during_streaming_keeps_question_and_offers_retry(
    launch, host, open_model, run_dir, browser_name
):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    question = "What happens to the height near 90 degrees?"
    model.script({"text": "A long answer that keeps arriving. " * 8, "chunks": 80, "delay_ms": 400})
    open_sine(page)
    page.locator("[data-testid=composer-input]").fill(question)
    page.locator("[data-testid=composer-send]").click()
    page.locator("[data-testid=tutor-reply][data-state=streaming]").last.wait_for(timeout=T)
    page.wait_for_function(
        "() => (document.querySelector('[data-testid=tutor-reply][data-state=streaming] [data-testid=reply-text]')?.textContent || '').length > 0",
        timeout=T,
    )
    page.reload(wait_until="load")
    page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=T)
    page.wait_for_selector("[data-testid=question][data-task]", timeout=T)
    page.locator("[data-testid=sent-message]", has_text=question).wait_for(timeout=T)
    error = page.locator("[data-testid=chat-error][data-code=unanswered]").last
    error.wait_for(timeout=T)
    assert error.locator("[data-testid=chat-error-retry]").is_visible()
    assert page.locator("[data-testid=tutor-reply][data-source=model][data-state=done]").count() == 0
    dump(page, run_dir, "reloaded")
    guard.check("chat reload")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_scene_update_moves_the_model_and_folds_the_previous_card(
    launch, host, open_model, run_dir, browser_name
):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    open_sine(page)
    card = page.locator("[data-testid=scene-card]")
    card.wait_for(timeout=T)
    assert card.locator("[data-testid=scene-canvas]").count() == 1
    readout = card.locator("[data-testid=scene-readout]")
    before = readout.inner_text()
    assert re.search(r"sin\s+55°", before), before
    block = {
        "kind": "scene_update",
        "params": [150],
        "lens": "compare",
        "start": 55,
        "target": 150,
        "marks": [55, 150],
    }
    text = "\n".join(["Watch the point move.", "", "```atlas-visual", json.dumps(block), "```", "", "Now it is at 150°."])
    model.script({"text": text, "chunks": 30, "delay_ms": 10})
    page.locator("[data-testid=composer-input]").fill("Move it to 150 degrees.")
    page.locator("[data-testid=composer-send]").click()
    done = wait_done(page)
    reply_card = done.locator("[data-testid=scene-card]")
    reply_card.wait_for(timeout=T)
    # The point travels from the block's start to its target.
    page.wait_for_function(
        "() => /150°/.test(document.querySelector('[data-testid=tutor-reply] [data-testid=scene-readout]')?.textContent || '')",
        timeout=T,
    )
    after = reply_card.locator("[data-testid=scene-readout]").text_content()
    assert re.search(r"sin\s+150°", after), after
    assert after != before
    # The opening card folded to scene-reopen; the reply's card is the one live model.
    reopen = page.locator("[data-testid=scene-reopen]")
    reopen.wait_for(timeout=T)
    assert reopen.count() == 1
    assert done.locator("[data-testid=scene-reopen]").count() == 0
    assert page.locator("[data-testid=scene-card]").count() == 1
    reopen.click()
    # The previous card opens again and the reply's card folds.
    page.wait_for_function(
        "() => !!document.querySelector('[data-testid=tutor-reply] [data-testid=scene-reopen]')"
        " && !document.querySelector('[data-testid=tutor-reply] [data-testid=scene-card]')",
        timeout=T,
    )
    live = page.locator("[data-testid=scene-card]")
    assert live.count() == 1 and done.locator("[data-testid=scene-card]").count() == 0
    assert re.search(r"sin\s+150°", live.locator("[data-testid=scene-readout]").text_content())
    dump(page, run_dir, "scene-update")
    guard.check("chat scene update")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_topic_policy_asks_once_in_a_topic_and_again_in_another(launch, host, open_model, run_dir, browser_name):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None, consent_policy="topic")
    open_sine(page)
    sheet = page.locator("[data-testid=consent-sheet][open]")
    box = page.locator("[data-testid=composer-input]")
    model.script(*({"text": f"Answer {i}.", "chunks": 2, "delay_ms": 5} for i in (1, 2, 3)))

    box.fill("First question?")
    box.press("Enter")
    sheet.wait_for(timeout=T)
    assert page.locator("[data-testid=consent-kind]").get_attribute("data-kind") == "free_chat"
    assert model.requests() == [], "sent before the learner allowed it"
    page.keyboard.press("Escape")
    page.wait_for_function("() => !document.querySelector('[data-testid=consent-sheet][open]')", timeout=T)
    assert model.requests() == [], "a declined request reached the provider"
    assert box.input_value() == "First question?"

    box.press("Enter")
    sheet.wait_for(timeout=T)
    sheet.locator("[data-testid=consent-allow]").click()
    wait_done(page)
    assert len(model.requests()) == 1

    # The approval covers the next messages of this topic.
    box.fill("Second question?")
    box.press("Enter")
    wait_done(page, count=2)
    assert sheet.count() == 0
    assert len(model.requests()) == 2

    # Another topic asks again.
    goto(page, host.origin, "lesson&thread=t-parabola")
    page.wait_for_selector("[data-testid=question][data-task]", timeout=T)
    box.fill("Third question?")
    box.press("Enter")
    sheet.wait_for(timeout=T)
    assert len(model.requests()) == 2
    sheet.locator("[data-testid=consent-allow]").click()
    wait_done(page)
    assert len(model.requests()) == 3
    dump(page, run_dir, "topic-policy")
    guard.check("chat topic policy")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_an_https_link_opens_through_the_host_and_an_http_link_does_not(
    launch, host, open_model, run_dir, browser_name
):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    open_sine(page)
    model.script({"text": "Read [the guide](https://example.com/guide) or [the old page](http://example.com/old).", "chunks": 3})
    page.locator("[data-testid=composer-input]").fill("Where can I read more?")
    page.locator("[data-testid=composer-send]").click()
    done = wait_done(page)
    opened: list[dict] = []
    page.on("request", lambda r: opened.append(r.post_data_json) if r.url.endswith("/invoke/open_link") else None)
    tabs: list = []
    ctx.on("page", lambda p: tabs.append(p))
    done.get_by_role("link", name="the guide").click()
    page.wait_for_function("() => !(window.__ATLAS_INFLIGHT__ > 0)", timeout=T)
    assert opened == [{"request": {"url": "https://example.com/guide"}}]
    done.get_by_role("link", name="the old page").click()
    page.locator("[data-testid=toast]", has_text="Only https and email links open from here").wait_for(timeout=T)
    assert len(opened) == 1, opened
    assert tabs == [] and len(ctx.pages) == 1, "a link opened a new tab"
    guard.check("chat links")
    ctx.close()

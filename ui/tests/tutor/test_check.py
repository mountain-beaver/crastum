"""Check understanding in a topic (MVP v2 session 5) with the loopback fixture model: the
tasks and the comparison of an explain answer are scripted replies; core tasks are graded by
atlas-core on the fixture host (contract: docs/tutor.md, Check understanding)."""

from __future__ import annotations

import json

import pytest
from models_support import open_advanced
from conftest import dump, open_desktop
from models_support import settle
from test_chat import wait_done
from test_tutor import ALL, T, add_provider, focused_on, goto, open_sine

# The answer of the core task: it must reach the page only from the learner's own typing.
KEY = "4831.25"
CORE_PROMPT = "What is one quarter of 19325?"
HINT = "Halve the number, then halve the result again."
EXPLAIN_PROMPT = "Why must the denominators match before adding fractions?"
POINTS = ["The parts must have the same size", "Then the parts can be counted together"]
SAMPLE = "Only parts of one size can be counted together."
QUESTION = "How do I add one quarter and one half?"


def core_task() -> dict:
    return {
        "kind": "core",
        "id": "quarter",
        "title": "A quarter",
        "prompt": CORE_PROMPT,
        "hint": HINT,
        "answer": {"kind": "numeric", "value": float(KEY), "calc": KEY},
    }


def explain_task() -> dict:
    return {"kind": "explain", "prompt": EXPLAIN_PROMPT, "key_points": POINTS, "sample_answer": SAMPLE}


def practice(*tasks: dict) -> dict:
    """A scripted model step: the reply of the micro-practice prompt."""
    return {"text": json.dumps({"title": "Fractions", "locale": "en", "tasks": list(tasks)}), "chunks": 4}


def rubric() -> dict:
    return {"text": json.dumps({"matched": [1], "feedback": "You named the size of the parts."}), "chunks": 3}


def answer_of_chat() -> dict:
    return {"text": "Make the denominators match first.", "chunks": 3}


# ------------------------------------------------------------------ helpers


def ask(page, text: str, *, replies: int = 1):
    page.locator("[data-testid=composer-input]").fill(text)
    page.locator("[data-testid=composer-send]").click()
    return wait_done(page, count=replies)


def topic_with_a_reply(launch, host, model, browser_name="chromium", *, viewport=(1440, 900), **provider):
    """The sine topic with one question answered by the fixture model."""
    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=viewport)
    add_provider(page, model, key=None, **provider)
    open_sine(page)
    model.script(answer_of_chat())
    ask(page, QUESTION)
    return ctx, page, guard


def card(page):
    return page.locator("[data-testid=micro-check]")


def phase(page, name: str):
    page.locator(f"[data-testid=micro-check][data-phase={name}]").wait_for(timeout=T)


def core_input(page):
    return card(page).locator("input").first


def verdict(page, name: str):
    result = card(page).locator(f"[data-testid=check-result][data-verdict={name}]")
    result.wait_for(timeout=T)
    return result


def badge(page, kind: str):
    page.locator(f"[data-testid=check-badge][data-kind={kind}]").wait_for(timeout=T)


def host_replies(page) -> list:
    """Every reply of the host from now on."""
    seen: list = []
    page.on("response", lambda r: seen.append(r) if "/invoke/" in r.url else None)
    return seen


def bodies(replies: list) -> dict[str, str]:
    out: dict[str, str] = {}
    for r in replies:
        name = r.url.rsplit("/", 1)[-1]
        out[name] = out.get(name, "") + r.text()
    return out


def has_field(value, name: str) -> bool:
    if isinstance(value, dict):
        return name in value or any(has_field(v, name) for v in value.values())
    return isinstance(value, list) and any(has_field(v, name) for v in value)


# ------------------------------------------------------------------ the main path


@pytest.mark.parametrize("browser_name", ALL)
def test_a_core_task_and_an_explain_task_end_in_a_summary_and_review(
    launch, host, open_model, run_dir, browser_name
):
    model = open_model
    ctx, page, guard = topic_with_a_reply(launch, host, model, browser_name)
    replies = host_replies(page)
    model.script(practice(core_task(), explain_task()), rubric())
    page.locator("[data-testid=message-check]").click()
    phase(page, "open")
    badge(page, "core")
    # The host opens the session first; until then the place of the prompt says so.
    prompt = page.locator("[data-testid=check-prompt]", has_text=CORE_PROMPT)
    prompt.wait_for(timeout=T)
    assert prompt.inner_text().strip() == CORE_PROMPT

    core_input(page).fill("4000")
    page.locator("[data-testid=check-submit]").click()
    verdict(page, "wrong")
    card(page).locator("[data-testid=hint-button]").click()
    hint = card(page).locator("[data-testid=hint-level]")
    hint.wait_for(timeout=T)
    assert HINT in hint.inner_text()

    # Nothing the page has got so far holds the key of the core task.
    settle(page)
    got = bodies(replies)
    assert CORE_PROMPT in got["practice_begin"], "the replies were not read"
    assert "practice_from_thread" in got and "attempt_submit" in got and "hint_request" in got, list(got)
    for name, text in got.items():
        assert KEY not in text, f"{name} carried the answer key"
    assert not has_field(json.loads(got["practice_from_thread"]), "answer")
    assert KEY not in page.content()

    core_input(page).fill(KEY)
    page.locator("[data-testid=check-submit]").click()
    verdict(page, "correct")
    next_button = page.locator("[data-testid=check-next]")
    assert next_button.inner_text().strip() == "Next question"
    next_button.click()

    badge(page, "ai")
    assert page.locator("[data-testid=check-prompt]").inner_text().strip() == EXPLAIN_PROMPT
    assert SAMPLE not in card(page).inner_text(), "the sample answer showed before an answer"
    page.locator("[data-testid=check-explain]").fill("Because the pieces have to be equally big.")
    page.locator("[data-testid=check-submit]").click()
    result = verdict(page, "partial")
    assert result.inner_text().strip() == "Part of it is there"
    # The points unfold under the verdict: read them once they are on the screen.
    page.wait_for_function(
        "() => document.querySelector('[data-testid=micro-check]')?.innerText.includes('Worth adding')", timeout=T
    )
    text = card(page).inner_text()
    assert "You mentioned" in text and "Worth adding" in text, text
    matched, missing = text.split("You mentioned", 1)[1].split("Worth adding", 1)
    assert POINTS[0] in matched and POINTS[1] not in matched
    assert POINTS[1] in missing
    # A model's opinion never looks like the core's verdict.
    assert card(page).locator(".correct").count() == 0
    assert "Core verified" not in card(page).inner_text()
    assert page.locator("[data-testid=check-badge]").get_attribute("data-kind") == "ai"
    assert len(model.requests()) == 3, "the chat reply, the tasks and the comparison"

    page.locator("[data-testid=check-next]").click()
    summary = page.locator("[data-testid=check-summary]")
    summary.wait_for(timeout=T)
    numbers = summary.inner_text()
    assert "0 of 1 solved independently" in numbers, numbers
    assert "1 solved with help" in numbers, numbers
    assert "1 answer compared by a model" in numbers, numbers
    assert page.locator("[data-testid=check-review]").inner_text().strip() == "Added to Review"
    dump(page, run_dir, "practice-summary")
    page.locator("[data-testid=check-open-review]").click()
    page.wait_for_function(
        "() => document.querySelector('[data-testid=shell]')?.dataset.route?.startsWith('practice/review')",
        timeout=T,
    )
    guard.check("practice main path")
    ctx.close()


def test_the_topic_header_starts_a_check_only_after_a_reply(launch, host, open_model, run_dir):
    model = open_model
    ctx, page, guard = open_desktop(launch("chromium"), host)
    add_provider(page, model, key=None)
    open_sine(page)
    header = page.locator("[data-testid=check-understanding]")
    page.locator("[data-testid=open-notes]").wait_for(timeout=T)
    assert header.count() == 0
    assert page.locator("[data-testid=message-check]").count() == 0
    model.script(answer_of_chat(), practice(explain_task()))
    ask(page, QUESTION)
    header.click()
    phase(page, "open")
    badge(page, "ai")
    assert len(model.requests()) == 2
    guard.check("practice from the header")
    ctx.close()


# ------------------------------------------------------------------ sending, failures, cancel


def test_every_request_of_a_check_is_sent_at_once_and_listed_in_the_log(launch, host, open_model, run_dir):
    model = open_model
    ctx, page, guard = open_desktop(launch("chromium"), host)
    add_provider(page, model, key=None)
    open_sine(page)
    model.script(answer_of_chat())
    page.locator("[data-testid=composer-input]").fill(QUESTION)
    page.locator("[data-testid=composer-send]").click()
    wait_done(page)
    assert len(model.requests()) == 1

    model.script(practice(explain_task()), rubric())
    page.locator("[data-testid=message-check]").click()
    phase(page, "open")
    assert len(model.requests()) == 2

    page.locator("[data-testid=check-explain]").fill("Equal parts can be counted.")
    page.locator("[data-testid=check-submit]").click()
    verdict(page, "partial")
    assert "Equal parts can be counted." in model.requests()[2]["user"]
    goto(page, host.origin, "settings/models")
    open_advanced(page)
    page.locator("[data-testid=meter-row]").first.wait_for(timeout=T)
    assert page.locator("[data-testid=meter-row]").count() == 3, "every request is in the log"
    guard.check("practice sends")
    ctx.close()


def test_the_chat_stays_open_beside_a_check_and_after_a_reload(launch, host, open_model, run_dir):
    model = open_model
    ctx, page, guard = topic_with_a_reply(launch, host, model)
    model.script(practice(core_task()), answer_of_chat())
    page.locator("[data-testid=message-check]").click()
    phase(page, "open")
    badge(page, "core")
    # A core task is open: the chat is not locked.
    ask(page, "Can you say it another way?", replies=2)
    core_input(page).fill(KEY)
    page.locator("[data-testid=check-submit]").click()
    verdict(page, "correct")
    page.locator("[data-testid=check-next]").click()
    page.locator("[data-testid=check-summary]").wait_for(timeout=T)
    model.script(answer_of_chat())
    ask(page, "And one more question?", replies=3)

    settle(page)
    page.reload(wait_until="load")
    page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=T)
    page.wait_for_selector("[data-testid=question][data-task]", timeout=T)
    page.locator("[data-testid=sent-message]", has_text="And one more question?").wait_for(timeout=T)
    model.script(answer_of_chat(), practice(explain_task()))
    ask(page, "Still there?", replies=4)
    page.locator("[data-testid=message-check]").click()
    phase(page, "open")
    badge(page, "ai")
    guard.check("practice chat and reload")
    ctx.close()


# ------------------------------------------------------------------ keyboard, a narrow window


def tab_to(page, testid: str, *, back: bool = False):
    """Presses Tab (or Shift+Tab) until the control has the focus."""
    for _ in range(80):
        if page.evaluate("() => document.activeElement?.dataset?.testid") == testid:
            return
        page.keyboard.press("Shift+Tab" if back else "Tab")
    raise AssertionError(f"{testid} was not reached by the keyboard")


def no_sideways_scroll(page, where: str):
    wide = page.evaluate(
        """() => [document.documentElement, document.querySelector('[data-testid=lesson-feed]')]
               .filter((e) => e && e.scrollWidth > e.clientWidth + 1)
               .map((e) => `${e.tagName} ${e.scrollWidth} > ${e.clientWidth}`)"""
    )
    assert wide == [], (where, wide)
    box = card(page).bounding_box()
    assert box is None or (box["x"] >= 0 and box["x"] + box["width"] <= 394), (where, box)


def test_a_core_task_by_keyboard_alone_in_a_393_px_window(launch, host, open_model, run_dir):
    model = open_model
    ctx, page, guard = open_desktop(launch("chromium"), host, viewport=(393, 852))
    add_provider(page, model, key=None)
    open_sine(page)
    model.script(answer_of_chat(), practice(core_task()))
    page.locator("[data-testid=composer-input]").focus()
    page.keyboard.type(QUESTION)
    page.keyboard.press("Enter")
    wait_done(page)

    tab_to(page, "message-check", back=True)
    page.keyboard.press("Enter")
    phase(page, "open")
    focused_on(page, "a.dataset.testid === 'check-prompt'")
    no_sideways_scroll(page, "task")
    page.keyboard.press("Tab")
    focused_on(page, "a.tagName === 'INPUT' && !!a.closest('[data-testid=micro-check]')")
    page.keyboard.type("4000")
    page.keyboard.press("Enter")
    verdict(page, "wrong")
    no_sideways_scroll(page, "wrong")
    page.keyboard.press("Control+a")
    page.keyboard.type(KEY)
    page.keyboard.press("Enter")
    verdict(page, "correct")
    focused_on(page, "a.dataset.testid === 'check-next'")
    page.keyboard.press("Enter")
    page.locator("[data-testid=check-summary]").wait_for(timeout=T)
    focused_on(page, "a.tagName === 'H3' && !!a.closest('[data-testid=micro-check]')")
    no_sideways_scroll(page, "summary")
    assert "1 solved on a later try" in page.locator("[data-testid=check-summary]").inner_text()
    tab_to(page, "check-continue")
    page.keyboard.press("Enter")
    focused_on(page, "a.dataset.testid === 'composer-input'")
    page.screenshot(path=str(run_dir / "practice-393.png"), animations="disabled")
    guard.check("practice keyboard")
    ctx.close()


def test_summary_shows_takeaways_and_saves_to_notes_at_393_px(launch, host, open_model, run_dir):
    model = open_model
    ctx, page, guard = topic_with_a_reply(launch, host, model, viewport=(393, 852))
    second_task = {
        "kind": "core",
        "id": "half",
        "title": "A half",
        "prompt": "What is one half of 20?",
        "hint": "Divide 20 by 2.",
        "answer": {"kind": "numeric", "value": 10.0, "calc": "10"},
    }
    takeaways = [
        {"text": "A quarter is half of a half.", "tasks": [1]},
        {"text": "Halving divides by two.", "tasks": [2]},
        {"text": "Common denominators make parts the same size.", "tasks": []},
    ]
    scripted = {
        "text": json.dumps(
            {"title": "Fractions", "locale": "en", "tasks": [core_task(), second_task], "takeaways": takeaways}
        ),
        "chunks": 4,
    }
    model.script(scripted)
    page.locator("[data-testid=message-check]").click()
    phase(page, "open")

    core_input(page).fill(KEY)
    page.locator("[data-testid=check-submit]").click()
    verdict(page, "correct")
    page.locator("[data-testid=check-next]").click()

    core_input(page).fill("12")
    page.locator("[data-testid=check-submit]").click()
    verdict(page, "wrong")
    core_input(page).fill("10")
    page.locator("[data-testid=check-submit]").click()
    verdict(page, "correct")
    page.locator("[data-testid=check-next]").click()

    page.locator("[data-testid=check-summary]").wait_for(timeout=T)
    focused_on(page, "a.tagName === 'H3' && !!a.closest('[data-testid=micro-check]')")
    no_sideways_scroll(page, "summary-points")

    head = card(page).locator("h3").inner_text().strip()
    assert "Check finished" in head and "1 of 2 solved independently" in head, head
    items = page.locator("[data-testid=check-points] li")
    assert items.count() == 3
    assert items.nth(0).get_attribute("data-fate") == "solved"
    assert "A quarter is half of a half." in items.nth(0).inner_text()
    assert "Solved" in items.nth(0).inner_text()
    assert items.nth(1).get_attribute("data-fate") == "tomorrow"
    assert "Halving divides by two." in items.nth(1).inner_text()
    assert "Comes back tomorrow" in items.nth(1).inner_text()
    assert items.nth(2).get_attribute("data-fate") == "open"
    assert "Common denominators make parts the same size." in items.nth(2).inner_text()
    assert "Not checked yet" in items.nth(2).inner_text()

    save = page.locator("[data-testid=check-save]")
    save.click()
    page.wait_for_function(
        "() => document.querySelector('[data-testid=check-save]')?.innerText.trim() === 'Saved to notes'",
        timeout=T,
    )
    page.screenshot(path=str(run_dir / "practice-takeaways-393.png"), animations="disabled")
    guard.check("practice takeaways")
    ctx.close()

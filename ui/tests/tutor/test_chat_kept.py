"""What the learner wrote and asked for is not lost by an ordinary gesture: a reply goes on while
they look elsewhere, a double click on Send does not stop it, a long first question is not cut,
and a message nothing could send is in the thread after a reload."""

from __future__ import annotations

from conftest import open_desktop
from test_chat import wait_done
from test_tutor import T, add_provider, goto, ipc, open_sine

LONG_REPLY = {"text": "A long explanation that keeps arriving piece by piece. " * 6, "chunks": 40, "delay_ms": 100}
STREAMING = "[data-testid=tutor-reply][data-source=model][data-state=streaming]"


def ask_on_start(page, origin, question):
    goto(page, origin, "start")
    page.locator("[data-testid=start-input]").fill(question)
    page.keyboard.press("Enter")
    page.locator("[data-testid=own-topic]").wait_for(timeout=T)
    return page.locator("[data-testid=shell]").get_attribute("data-thread")


def stored(page, thread):
    # A reply reads as done a moment before the host has written its last row.
    page.wait_for_function("() => !(window.__ATLAS_INFLIGHT__ > 0)", timeout=T)
    return ipc(page, "thread_open", {"thread_id": thread})["messages"]


def open_row(page, thread):
    page.locator(f"[data-testid=topic-row][data-topic-id={thread}] [data-testid=topic-open]").click()
    page.wait_for_function("t => document.querySelector('[data-testid=shell]').dataset.thread === t", arg=thread, timeout=T)


def test_a_reply_goes_on_while_the_learner_looks_elsewhere(launch, host, open_model):
    ctx, page, guard = open_desktop(launch("chromium"), host)
    add_provider(page, open_model, key=None)
    first = ask_on_start(page, host.origin, "What is an atom?")
    wait_done(page)
    other = ask_on_start(page, host.origin, "What is a verb?")
    wait_done(page)
    open_row(page, first)
    open_model.script(LONG_REPLY, {"text": "The other topic answers too."})
    box = page.locator("[data-testid=composer-input]")
    box.fill("Explain it at length")
    box.press("Enter")
    page.locator(STREAMING).wait_for(timeout=T)
    # Another topic answers meanwhile, and Review is opened on the way back.
    open_row(page, other)
    assert page.locator("[data-testid=composer-stop]").count() == 0
    box.fill("And a noun?")
    box.press("Enter")
    wait_done(page, count=2)
    page.locator("[data-testid=nav-practice]").click()
    open_row(page, first)
    page.locator("[data-testid=composer-stop]").wait_for(timeout=T)
    wait_done(page, count=2)
    assert page.locator("[data-testid=chat-error]").count() == 0
    reply = stored(page, first)[-1]
    assert reply["status"] == "complete" and reply["body"].strip() == LONG_REPLY["text"].strip()
    guard.check("reply while away")
    ctx.close()


def test_a_double_click_on_send_does_not_stop_the_reply(launch, host, open_model):
    ctx, page, guard = open_desktop(launch("chromium"), host)
    add_provider(page, open_model, key=None)
    thread = ask_on_start(page, host.origin, "What is an atom?")
    wait_done(page)
    open_model.script({"text": "Still here after two clicks.", "chunks": 20, "delay_ms": 100})
    page.locator("[data-testid=composer-input]").fill("Sent with a double click")
    page.locator("[data-testid=composer-send]").dblclick()
    wait_done(page, count=2)
    assert stored(page, thread)[-1]["status"] == "complete"
    assert page.locator("[data-testid=chat-error]").count() == 0
    guard.check("double click send")
    ctx.close()


def test_a_long_question_on_start_is_not_cut(launch, host):
    ctx, page, guard = open_desktop(launch("chromium"), host, route="start")
    field = page.locator("[data-testid=start-input]")
    send = page.locator("[data-testid=start-submit]")
    threads = len(ipc(page, "thread_list", {"include_archived": True}))
    at_limit = "x" * 3991 + " THE-END?"
    field.fill("y" * 4001)
    assert len(field.input_value()) == 4001 and send.is_disabled()
    assert "1" in page.locator("[data-testid=start-counter]").inner_text()
    field.press("Enter")
    page.wait_for_timeout(500)
    assert len(ipc(page, "thread_list", {"include_archived": True})) == threads
    # At the limit it goes, whole.
    field.fill(at_limit)
    assert send.is_enabled()
    field.press("Enter")
    page.locator("[data-testid=own-topic]").wait_for(timeout=T)
    page.get_by_text("THE-END?").first.wait_for(timeout=T)
    guard.check("long first question")
    ctx.close()


def test_a_refused_message_survives_a_reload_and_the_offline_answer_stores_it_once(launch, host, open_model):
    ctx, page, guard = open_desktop(launch("chromium"), host)
    add_provider(page, open_model, key=None)
    open_sine(page)
    thread = page.locator("[data-testid=shell]").get_attribute("data-thread")
    ipc(page, "preferences_update", {"skills_off": ["question"]})
    box = page.locator("[data-testid=composer-input]")
    question = "Why does the sine repeat?"
    box.fill(question)
    box.press("Enter")
    page.locator("[data-testid=chat-error][data-code=skill_off]").wait_for(timeout=T)
    assert [m["body"] for m in stored(page, thread) if m["kind"] == "learner"] == [question]
    goto(page, host.origin, f"lesson&thread={thread}")
    page.locator("[data-testid=chat-error][data-code=unanswered]").wait_for(timeout=T)
    # Refused again, then answered by the script: still one question, and no error line.
    page.locator("[data-testid=chat-error-retry]").click()
    page.locator("[data-testid=chat-error-offline]").click()
    page.wait_for_function("() => !document.querySelector('[data-testid=chat-error]') && !(window.__ATLAS_INFLIGHT__ > 0)", timeout=T)
    assert [m["body"] for m in stored(page, thread) if m["kind"] == "learner"] == [question]
    assert page.locator("[data-testid=toast].alert").count() == 0
    guard.check("refused message kept")
    ctx.close()

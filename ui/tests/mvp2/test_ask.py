"""Delight test, check 2: the learner asks any question, in Russian or in English, from Start
and reads a streamed answer with typeset math (docs/mvp-v2/PRODUCT_SPEC.md, section 7)."""

from __future__ import annotations

import pytest
from mvp2_support import ALL, T, connect_model, goto, open_desktop, restart, settle, shot, wait_done

RU_QUESTION = "Почему в прямоугольном треугольнике квадраты катетов дают квадрат гипотенузы?"
RU_SENTENCE = "Теорема Пифагора связывает стороны прямоугольного треугольника"
RU_REPLY = (
    f"{RU_SENTENCE}: $a^2 + b^2 = c^2$.\n\n$$c = \\sqrt{{a^2 + b^2}}$$\n\n"
    "Гипотенуза всегда длиннее каждого из катетов."
)
EN_QUESTION = "How do I find the area of a circle from its radius?"
EN_SENTENCE = "The area of a circle grows with the square of its radius"
EN_REPLY = f"{EN_SENTENCE}: $A = \\pi r^2$.\n\n$$A = \\int_0^r 2 \\pi t \\, dt$$\n\nDouble the radius and the area is four times as large."
STREAMING = """() => {
  const text = document.querySelector('[data-testid=tutor-reply][data-source=model][data-state=streaming] [data-testid=reply-text]')
  const done = document.querySelector('[data-testid=tutor-reply][data-source=model][data-state=done]')
  return !done && !!text && text.textContent.trim().length > 0
}"""


def start_topic(page, question: str) -> str:
    """The learner types a question on Start, presses Enter and lands in a new topic."""
    goto(page, "start")
    page.locator("[data-testid=start-input]").fill(question)
    page.keyboard.press("Enter")
    page.locator("[data-testid=own-topic]").wait_for(timeout=T)
    return page.locator("[data-testid=shell]").get_attribute("data-thread")


def topic_row(page, thread: str):
    """The learner's topic in the sidebar."""
    return page.locator(f"[data-testid=sidebar] [data-testid=topic-row][data-topic-id='{thread}']")


def open_from_sidebar(page, thread: str):
    """The learner opens a topic of theirs from the sidebar."""
    topic_row(page, thread).locator("[data-testid=topic-open]").click()
    page.wait_for_function(
        "t => document.querySelector('[data-testid=shell]')?.dataset.thread === t", arg=thread, timeout=T
    )
    page.locator("[data-testid=own-topic]").wait_for(timeout=T)


def read_answer(page, question: str, sentence: str):
    """The learner sees their question once and a finished answer with inline and display math."""
    done = wait_done(page)
    done.locator(".math-display .katex-display").first.wait_for(timeout=T)
    assert sentence in done.locator("[data-testid=reply-text]").inner_text()
    assert done.locator(".math-inline .katex").count() >= 1
    assert page.locator(".katex-error").count() == 0
    sent = page.locator("[data-testid=sent-message]")
    assert sent.count() == 1 and sent.inner_text().strip() == question
    # KaTeX keeps its TeX source in an annotation: it is left out of what counts as raw.
    visible = page.evaluate(
        """() => { const copy = document.body.cloneNode(true)
          copy.querySelectorAll('.katex, script, style').forEach(e => e.remove())
          return copy.textContent }"""
    )
    for raw in ("$", "\\sqrt", "\\int", '{"', '":'):
        assert raw not in visible, f"raw {raw!r} on the page"


def ask_and_read(page, model, question: str, sentence: str, reply: str) -> str:
    """The learner asks on Start, watches the answer arrive and reads it."""
    before, named = len(model.asked()), len(model.labels())
    model.script({"text": reply, "chunks": 40, "delay_ms": 120})
    thread = start_topic(page, question)
    page.wait_for_function(STREAMING, timeout=T)
    read_answer(page, question, sentence)
    settle(page)
    topic_row(page, thread).wait_for(timeout=T)
    requests = model.asked()[before:]
    assert len(requests) == 1, "the question was not sent exactly once"
    assert question in requests[0]["user"], requests[0]["user"]
    labels = model.labels()[named:]
    assert len(labels) == 1, "a new topic is named once, after its first reply"
    assert question in labels[0]["user"], labels[0]["user"]
    return thread


@pytest.mark.parametrize("browser_name", ALL)
def test_a_russian_and_an_english_question_get_a_streamed_answer_with_math(
    launch, host, host_factory, open_model, run_dir, browser_name
):
    """The learner asks in both languages, then restarts the app and finds both topics as they were."""
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    connect_model(page, model)
    asked = [(RU_QUESTION, RU_SENTENCE, RU_REPLY), (EN_QUESTION, EN_SENTENCE, EN_REPLY)]
    topics = []
    for language, (question, sentence, reply) in zip(("ru", "en"), asked):
        topics.append(ask_and_read(page, model, question, sentence, reply))
        shot(page, run_dir, f"ask-{language}-{browser_name}")
    assert len(set(topics)) == 2
    guard.check("ask")

    host = restart(ctx, host, host_factory)
    ctx, page, guard = open_desktop(launch(browser_name), host, route="start")
    for thread, (question, sentence, _) in zip(topics, asked):
        open_from_sidebar(page, thread)
        read_answer(page, question, sentence)
    assert (len(model.asked()), len(model.labels())) == (2, 2), "opening a stored topic asked the model again"
    shot(page, run_dir, f"ask-restarted-{browser_name}")
    guard.check("ask after a restart")
    ctx.close()

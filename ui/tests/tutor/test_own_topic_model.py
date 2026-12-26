"""An own topic made with Enter on Start, with a model bound (stage MVP):
the question goes out by itself when a model is connected, a typed question still reaches
the model, and without a model the topic points to connecting one and waits for its button."""

from __future__ import annotations

import pytest
from conftest import open_desktop
from test_tutor import ALL, T, add_provider, goto


def own_topic(page, origin, title):
    goto(page, origin, "start")
    page.locator("[data-testid=start-input]").fill(title)
    page.keyboard.press("Enter")
    page.locator("[data-testid=own-topic]").wait_for(timeout=T)
    return page.locator("[data-testid=shell]").get_attribute("data-thread")


@pytest.mark.parametrize("browser_name", ALL)
def test_an_own_topic_sends_its_question_by_itself(launch, host, open_model, run_dir, browser_name):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None, label="Fixture model")
    question = "Percentages for shopping"
    model.script({"text": "A percentage is a hundredth part.", "chunks": 4})
    thread = own_topic(page, host.origin, question)
    reply = page.locator("[data-testid=tutor-reply][data-source=model][data-state=done]").last
    reply.wait_for(timeout=T)
    assert page.locator("[data-testid=shell]").get_attribute("data-thread") == thread
    assert question in model.requests()[0]["user"]
    # One topic in the sidebar, not a second one beside it.
    assert page.locator("[data-testid=sidebar]").locator(
        "[data-testid=topic-open]", has_text=question
    ).count() == 1
    page.screenshot(path=str(run_dir / "own-intro.png"), animations="disabled")
    # After a reload the topic still opens on its conversation.
    goto(page, host.origin, None)
    page.locator(f"[data-testid=topic-row][data-topic-id={thread}] [data-testid=topic-open]").click()
    page.locator("[data-testid=own-topic]").wait_for(timeout=T)
    page.locator("[data-testid=sent-message]", has_text=question).wait_for(timeout=T)
    page.locator("[data-testid=tutor-reply][data-source=model][data-state=done]").last.wait_for(timeout=T)
    guard.check("own topic opening")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_a_question_in_an_own_topic_reaches_the_model(launch, host, open_model, run_dir, browser_name):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    question = "Why is 2+2 equal to 4?"
    model.script(
        {"text": "It is the definition of addition.", "chunks": 3},
        {"text": "Two pairs make four.", "chunks": 3},
    )
    opening = "Prove that 2+2 = 4"
    own_topic(page, host.origin, opening)
    done = page.locator("[data-testid=tutor-reply][data-source=model][data-state=done]").last
    done.wait_for(timeout=T)
    assert [opening in r["user"] for r in model.asked()] == [True]
    page.locator("[data-testid=composer-input]").fill(question)
    page.keyboard.press("Enter")
    page.wait_for_function(
        "() => document.querySelectorAll('[data-testid=tutor-reply][data-source=model][data-state=done]').length >= 2",
        timeout=T,
    )
    assert len(model.asked()) == 2
    assert question in model.asked()[1]["user"]
    # The topic is named once, after its first reply (D-115, D-118).
    assert len(model.labels()) == 1 and opening in model.labels()[0]["user"]
    guard.check("own topic question")
    ctx.close()


def test_without_a_model_the_own_topic_points_to_settings(launch, host, open_model, run_dir):
    ctx, page, guard = open_desktop(launch("chromium"), host)
    question = "French irregular verbs"
    thread = own_topic(page, host.origin, question)
    assert page.locator("[data-testid=own-build]").count() == 0
    assert page.locator("[data-testid=learner-message]").inner_text().strip() == question
    assert page.locator("[data-testid=connect-card]").is_visible()
    page.locator("[data-testid=connect-key]").click()
    page.locator("[data-testid=add-preset]").first.wait_for(timeout=T)

    # A model connected later is not sent the old question by itself: the topic offers its button.
    add_provider(page, open_model, key=None)
    model = open_model
    model.script({"text": "Les verbes irréguliers sont many.", "chunks": 3})
    # The Settings window covers the topics.
    page.locator("[data-testid=settings-close]").click()
    page.locator(f"[data-testid=topic-row][data-topic-id={thread}] [data-testid=topic-open]").click()
    page.locator("[data-testid=own-topic]").wait_for(timeout=T)
    ask = page.locator("[data-testid=own-ask]")
    ask.wait_for(timeout=T)
    assert model.requests() == []
    ask.click()
    done = page.locator("[data-testid=tutor-reply][data-source=model][data-state=done]").last
    done.wait_for(timeout=T)
    assert question in model.requests()[0]["user"]
    guard.check("own topic no model")
    ctx.close()


def test_a_first_question_is_sent_once_and_not_again_on_return(launch, host, open_model, run_dir):
    model = open_model
    ctx, page, guard = open_desktop(launch("chromium"), host)
    add_provider(page, model, key=None)
    model.script({"text": "A knot is a closed loop.", "chunks": 2})
    thread = own_topic(page, host.origin, "Knot theory")
    page.locator("[data-testid=tutor-reply][data-source=model][data-state=done]").wait_for(timeout=T)
    assert len(model.asked()) == 1
    # Away and back without a reload: nothing is sent a second time.
    page.locator("[data-testid=nav-practice]").click()
    page.locator("[data-testid=own-topic]").wait_for(state="detached", timeout=T)
    page.locator(f"[data-testid=topic-row][data-topic-id={thread}] [data-testid=topic-open]").click()
    page.locator("[data-testid=own-topic]").wait_for(timeout=T)
    page.wait_for_timeout(500)
    assert (len(model.asked()), len(model.labels())) == (1, 1), "the question was sent again by itself"
    guard.check("own topic sent once")
    ctx.close()


def test_a_second_question_without_a_model_stays_in_the_composer(launch, host, run_dir):
    ctx, page, guard = open_desktop(launch("chromium"), host)
    own_topic(page, host.origin, "Knot theory")
    box = page.locator("[data-testid=composer-input]")
    box.fill("And what is a braid?")
    box.press("Enter")
    page.locator("[data-testid=toast]", has_text="Connect a model to get an answer").wait_for(timeout=T)
    assert box.input_value() == "And what is a braid?"
    assert page.locator("[data-testid=learner-message]").inner_text().strip() == "Knot theory"
    guard.check("own topic second question")
    ctx.close()

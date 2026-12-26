"""After a miss Review shows the learner's answer and beside it the right one: a German gap
sentence and a choice. Nothing of it is on the screen before the verdict."""

from __future__ import annotations

import json

import pytest
from mvp2_support import ALL, T, connect_model, open_desktop, restart, settle, wait_done
from support import begin_review, open_options
from test_ask import start_topic
from test_check_to_review import DAY_MS, answer, check, open_review, pick
from test_code_task import looks

GAP = {
    "kind": "core",
    "id": "dativ",
    "title": "Artikel im Dativ",
    "prompt": "Ich helfe ___ Mann.",
    "hint": "helfen takes the dative.",
    "answer": {"kind": "text", "accept": ["dem"], "say": "the article", "lang": "de"},
}
CHOICE = {
    "kind": "core",
    "id": "kasus",
    "title": "Der Kasus",
    "prompt": "Which case follows helfen?",
    "hint": "Ask: whom do you give the help to?",
    "answer": {
        "kind": "choice",
        "options": [{"key": "a", "text": "Dativ"}, {"key": "b", "text": "Akkusativ"}],
        "correct": "a",
    },
}


@pytest.mark.parametrize("browser_name", ALL[:1])
def test_review_shows_the_right_answer_after_a_miss(launch, host, host_factory, open_model, run_dir, browser_name):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    connect_model(page, model)
    model.script({"text": "helfen takes the dative.", "chunks": 2})
    start_topic(page, "When is it the dative?")
    wait_done(page)
    model.script({"text": json.dumps({"title": "Dativ", "locale": "en", "tasks": [GAP, CHOICE]}), "chunks": 4})
    page.locator("[data-testid=message-check]").click()
    page.locator("[data-testid=micro-check][data-phase=open]").wait_for(timeout=T)
    # A miss and then the right answer: the card comes back tomorrow.
    check(page).locator("input").first.fill("den")
    answer(page, "wrong")
    check(page).locator("input").first.fill("dem")
    answer(page, "correct")
    page.locator("[data-testid=check-next]").click()
    pick(page, "b", "wrong")
    pick(page, "a", "correct")
    page.locator("[data-testid=check-next]").click()
    page.locator("[data-testid=check-summary]").wait_for(timeout=T)
    settle(page)

    host = restart(ctx, host, lambda: host_factory(days_later=1))
    ctx, page, guard = open_desktop(launch(browser_name), host, route="start")
    page.clock.set_system_time(page.evaluate("Date.now()") / 1000 + DAY_MS / 1000)
    # The first load ran on the old clock of the page: load again, both clocks a day on.
    settle(page)  # WebKit reports a request cut off by the reload as an error of the page
    page.reload()
    open_review(page)
    begin_review(page, 2, T)
    seen = []
    for _ in range(2):
        item = page.locator("[data-testid=review-item]")
        item.wait_for(timeout=T)
        assert page.locator("[data-testid=review-right]").count() == 0
        field = item.locator("input[type=text], input:not([type])")
        if field.count():
            seen.append("gap")
            assert "dem" not in item.inner_text().split()
            field.first.fill("das")
            mine, right = "das", "dem"
        else:
            seen.append("choice")
            open_options(item)
            item.locator("[data-testid=choice]", has_text="Akkusativ").click()
            mine, right = "Akkusativ", "Dativ"
        page.locator("[data-testid=review-check]").click()
        verdict = page.locator("[data-testid=review-verdict]")
        verdict.wait_for(timeout=T)
        assert verdict.get_attribute("data-correct") == "false"
        assert mine in verdict.inner_text()
        assert verdict.locator("[data-testid=review-right]").inner_text().split() == ["Answer", right]
        looks(page, run_dir, f"review-{seen[-1]}")
        page.wait_for_timeout(700)
        page.locator("[data-testid=review-next]").click()
        verdict.wait_for(state="detached", timeout=T)
    assert sorted(seen) == ["choice", "gap"]
    guard.check("the right answer after a miss")
    ctx.close()

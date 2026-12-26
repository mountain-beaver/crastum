"""A folder with a test date (D-118): a topic with a checked task is moved into it, and the
folder's page counts the days to the test and offers to prepare, before anything is due."""

from __future__ import annotations

import json
from datetime import date, timedelta

import pytest
from mvp2_support import ALL, T, connect_model, goto, open_desktop, restart, settle, shot, wait_done
from support import begin_review
from test_ask import start_topic, topic_row
from test_check_to_review import QUESTION, answer, check, produced_task

DAYS = 10


@pytest.mark.parametrize("browser_name", ALL)
def test_a_folder_with_a_test_date_offers_to_prepare(
    launch, host, host_factory, open_model, run_dir, browser_name
):
    """The learner checks a topic, files it into a folder with a test date and prepares."""
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    connect_model(page, model)
    model.script({"text": "Make the denominators match first.", "chunks": 3})
    thread = start_topic(page, QUESTION)
    wait_done(page)
    model.script({"text": json.dumps({"title": "Fractions", "locale": "en", "tasks": [produced_task()]}), "chunks": 4})
    page.locator("[data-testid=message-check]").click()
    check(page).locator("input").first.fill("0.75")
    answer(page, "correct")
    page.locator("[data-testid=check-next]").click()
    page.locator("[data-testid=check-summary]").wait_for(timeout=T)
    settle(page)

    page.get_by_role("button", name="New folder").first.click()
    page.locator("[data-testid=folder-name]").fill("Fractions test")
    page.get_by_role("radio", name="Other", exact=True).check()
    page.locator("[data-testid=folder-date]").fill((date.today() + timedelta(days=DAYS)).isoformat())
    page.locator("[data-testid=folder-save]").click()
    page.locator("[data-testid=folder-save]").wait_for(state="hidden", timeout=T)
    settle(page)
    row = topic_row(page, thread)
    row.hover()
    row.locator("[data-testid=topic-menu]").click()
    page.get_by_role("menuitem", name="Move to").click()
    page.get_by_role("menuitem", name="Other / Fractions test").click()
    settle(page)
    page.locator("[data-testid=sidebar]").get_by_text("Fractions test", exact=True).click()
    page.locator("[data-testid=folder-actions]").wait_for(timeout=T)
    folder = page.locator("[data-testid=shell]").get_attribute("data-route")

    # A card answered today has said what it can (D-113): the learner prepares the next day, a
    # day before the card is due.
    later = restart(ctx, host, lambda: host_factory(days_later=1))
    ctx, page, guard = open_desktop(launch(browser_name), later, route="settings/interface")
    page.clock.set_system_time(page.evaluate("Date.now()") / 1000 + 86_400)
    page.locator("[data-setting=language] select").select_option(label="Русский")
    page.wait_for_function("() => document.documentElement.lang === 'ru'", timeout=T)
    goto(page, folder)
    page.locator("[data-testid=folder-actions]").wait_for(timeout=T)
    exam = page.locator("[data-testid=exam-card]")
    exam.wait_for(timeout=T)
    assert exam.locator(".count b").inner_text() == str(DAYS - 1), "a day has passed"
    prepare = page.locator("[data-testid=place-prepare]")
    assert prepare.inner_text().strip() == "Подготовиться"
    shot(page, run_dir, f"folder-test-{browser_name}")

    # The card is due tomorrow: preparing offers it all the same.
    prepare.click()
    item = page.locator("[data-testid=review-item], [data-testid=review-start]").first
    item.wait_for(timeout=T)
    if page.locator("[data-testid=review-start]").is_visible():
        begin_review(page, timeout=T)
    assert page.locator("[data-testid=review-item]").get_attribute("data-task") == produced_task()["id"]
    guard.check("prepare for a test")
    ctx.close()

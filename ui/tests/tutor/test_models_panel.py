"""Settings > Models (MVP v2 session 5) with real controls: Save & Test of a new provider that
fails or passes, editing without retyping the key, removal, a custom CLI picked through the
host's dialog and a detected program. Programs are fake scripts in the host's own `PATH`."""

from __future__ import annotations

import re

import pytest
from conftest import CANARY_KEY, dump, fake_program, note_planted, open_desktop
from models_support import connected, fill_provider, open_add, open_advanced, open_maker, provider_row, settle
from test_tutor import ALL, T, close_provider_sheet, edit_provider, focused_on, ipc

WRONG_KEY = "ATLAS-WRONG-KEY-b41e07"
LABEL = "Fixture model"


def key_traces(page, key: str) -> list[str]:
    """Where the page holds `key`: its DOM, the values of its fields and its storage."""
    found = page.evaluate(
        """async (key) => {
          const found = []
          if ([...document.querySelectorAll('input, textarea')].some((e) => e.value.includes(key))) found.push('field')
          for (const [name, store] of [['localStorage', localStorage], ['sessionStorage', sessionStorage]])
            if (JSON.stringify({ ...store }).includes(key)) found.push(name)
          for (const { name } of (await indexedDB.databases?.()) ?? []) found.push(`indexedDB ${name}`)
          return found
        }""",
        key,
    )
    return found + (["dom"] if key in page.content() else [])


def providers(page) -> list[dict]:
    settle(page)
    return ipc(page, "tutor_config_get")["providers"]


@pytest.mark.parametrize("browser_name", ALL)
def test_a_key_provider_fails_is_cancelled_then_connects_keeps_its_key_and_is_removed(
    launch, host, model, run_dir, browser_name
):
    ctx, page, guard = open_desktop(launch(browser_name), host, route="settings/models")
    note_planted(run_dir, "Models panel (add, edit, remove)")

    # A wrong key: the sheet says why and offers to keep the provider or to cancel.
    fill_provider(page, label=LABEL, endpoint=model.endpoint, key=WRONG_KEY)
    error = page.locator("[data-testid=provider-error][data-code=http_unauthorized]")
    error.wait_for(timeout=T)
    assert "The test did not pass" in error.inner_text()
    sheet = page.get_by_role("dialog", name="Custom OpenAI-compatible")
    assert page.locator("[data-testid=provider-keep]").is_visible()
    sheet.get_by_role("button", name="Cancel", exact=True).click()
    page.locator("[data-testid=provider-form]").wait_for(state="hidden", timeout=T)
    provider_row(page, LABEL).wait_for(state="detached", timeout=T)
    assert providers(page) == []
    assert key_traces(page, WRONG_KEY) == []

    # The right key: the sheet closes, the provider answers and the sidebar names it.
    fill_provider(page, label=LABEL, endpoint=model.endpoint, key=CANARY_KEY)
    row = connected(page, LABEL)
    row.locator("[data-testid=provider-active]").wait_for(timeout=T)
    switcher = page.locator("[data-testid=model-switcher]")
    page.wait_for_function(
        "label => document.querySelector('[data-testid=model-switcher]')?.ariaLabel.includes(label)",
        arg=LABEL,
        timeout=T,
    )
    assert LABEL in switcher.get_attribute("aria-label")
    assert key_traces(page, CANARY_KEY) == []

    # An edit that leaves the key field empty keeps the key: the keyed server passes the test.
    pid = row.get_attribute("data-id")
    edit_provider(page, pid)
    assert page.locator("[data-testid=provider-key]").input_value() == ""
    renamed = "Fixture model renamed"
    page.locator("[data-testid=provider-label]").fill(renamed)
    page.locator("[data-testid=provider-save-test]").click()
    row = connected(page, renamed)
    row.locator("[data-testid=provider-key-state][data-has-key=true]").wait_for(timeout=T)
    assert row.get_attribute("data-id") == pid
    assert key_traces(page, CANARY_KEY) == []

    # Remove asks first.
    row.locator("[data-testid=provider-remove]").click()
    dialog = page.get_by_role("dialog", name=re.compile("Remove Fixture model renamed"))
    dialog.wait_for(timeout=T)
    assert len(providers(page)) == 1
    page.locator("[data-testid=provider-remove-cancel]").click()
    dialog.wait_for(state="hidden", timeout=T)
    assert row.count() == 1 and len(providers(page)) == 1
    row.locator("[data-testid=provider-remove]").click()
    page.locator("[data-testid=provider-remove-confirm]").click()
    row.wait_for(state="detached", timeout=T)
    assert providers(page) == []
    dump(page, run_dir, "models-panel")
    guard.check("models panel")
    ctx.close()


def test_a_custom_cli_is_picked_in_the_dialog_and_connects(launch, host_factory, run_dir):
    program = fake_program(run_dir / "apps", "my-model", "exit 0\n")
    host = host_factory(program=program)
    ctx, page, guard = open_desktop(launch("chromium"), host, route="settings/models")
    open_add(page, "cli")
    page.locator("[data-testid=provider-label]").fill("My program")
    # The path is never typed: without a picked program nothing is saved.
    page.locator("[data-testid=provider-save-test]").click()
    page.locator("[data-testid=provider-error]").wait_for(timeout=T)
    focused_on(page, "a.dataset.testid === 'provider-program'")
    assert providers(page) == []
    page.locator("[data-testid=provider-program]").click()
    page.locator("[data-testid=provider-form] p", has_text=str(program)).wait_for(timeout=T)
    page.locator("[data-testid=provider-save-test]").click()
    row = connected(page, "My program")
    assert row.get_attribute("data-kind") == "custom_cli"
    row.locator("[data-testid=provider-active]").wait_for(timeout=T)
    saved = providers(page)
    assert [(p["kind"], p["endpoint"]) for p in saved] == [("custom_cli", str(program))]
    guard.check("models custom cli")
    ctx.close()


def test_a_detected_program_asks_to_sign_in_and_connects_after_it(launch, host_factory, run_dir):
    # A fake Codex that is signed out until a marker file appears beside it.
    codex = fake_program(
        run_dir / "bin",
        "codex",
        'case "$1" in\n'
        "  --version) echo 'codex-cli 0.177.4' ;;\n"
        '  login) if [ -f "$0.signed-in" ]; then echo \'Logged in\'; else echo \'Not logged in\' >&2; exit 1; fi ;;\n'
        "  *) exit 1 ;;\n"
        "esac\n",
    )
    marker = codex.with_name("codex.signed-in")
    assert not marker.exists(), "use a new --runs folder"
    host = host_factory()
    ctx, page, guard = open_desktop(launch("chromium"), host, route="settings/models")
    card = page.locator("[data-testid=detected-card][data-kind=codex_cli]")
    page.locator("[data-testid=detected-card][data-kind=codex_cli][data-status=ready]").wait_for(timeout=T)
    open_maker(page, "claude")
    page.locator("[data-testid=detected-card][data-kind=claude_cli][data-status=missing]").wait_for(timeout=T)
    card.locator("[data-testid=detected-use]").click()
    page.locator("[data-testid=detected-card][data-kind=codex_cli][data-status=signIn]").wait_for(timeout=T)
    assert "codex" in card.locator("[data-testid=detected-command]").inner_text()
    marker.write_text("")
    card.locator("[data-testid=detected-recheck]").click()
    page.locator("[data-testid=answers-now][data-state=answering][data-of=openai]").wait_for(timeout=T)
    open_maker(page, "openai")
    page.locator("[data-testid=provider-row][data-kind=codex_cli] [data-testid=provider-active]").wait_for(timeout=T)
    assert [p["kind"] for p in providers(page)] == ["codex_cli"]
    guard.check("models detected")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_the_early_start_of_claude_is_off_until_the_learner_turns_it_on(launch, host, model, run_dir, browser_name):
    ctx, page, guard = open_desktop(launch(browser_name), host, route="settings/models")
    settle(page)
    assert ipc(page, "tutor_config_get")["claude_ready"] is False

    open_advanced(page)
    toggle = page.locator("[data-testid=claude-ready-toggle]")
    toggle.scroll_into_view_if_needed()
    assert toggle.get_attribute("aria-checked") == "false"
    toggle.click()
    page.wait_for_function(
        "() => document.querySelector('[data-testid=claude-ready-toggle]').getAttribute('aria-checked') === 'true'",
        timeout=T,
    )
    assert ipc(page, "tutor_config_get")["claude_ready"] is True

    # The choice is kept by the host, not by the page.
    page.reload()
    settle(page)
    open_advanced(page)
    assert toggle.get_attribute("aria-checked") == "true"
    toggle.click()
    page.wait_for_function(
        "() => document.querySelector('[data-testid=claude-ready-toggle]').getAttribute('aria-checked') === 'false'",
        timeout=T,
    )
    assert ipc(page, "tutor_config_get")["claude_ready"] is False

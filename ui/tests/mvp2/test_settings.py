"""The learner manages their model, their data and reads what leaves the device in Settings
(docs/mvp-v2/PRODUCT_SPEC.md, sections 5 and 7). No bucket and no network is contacted."""

from __future__ import annotations

import json
import re

import pytest
from models_support import connected, fill_provider, show_provider
from mvp2_support import ALL, T, connect_model, goto, open_desktop, restart, settle, shot
from support import BROWSERS, ROOT
from tutor_conftest import CANARY_KEY, model  # noqa: F401  (a fixture model that requires a key)

PAGES = [pytest.param(b, (1440, 900), id=b) for b in BROWSERS] + [
    pytest.param("chromium", (393, 852), id="chromium-393")
]
LABEL = "Fixture model"
RENAMED = "Fixture model renamed"
SECRET = "CANARY-SYNC-SECRET-mvp2"
VERSION = json.loads((ROOT / "ui" / "package.json").read_text())["version"]


def assert_not_on_page(page, secret: str):
    """The secret is nowhere in the markup, in a field or in the browser's storage."""
    held = page.evaluate(
        """() => [
          document.documentElement.outerHTML,
          ...[...document.querySelectorAll('input, textarea')].map((e) => e.value),
          JSON.stringify(localStorage), JSON.stringify(sessionStorage), location.href,
        ].join('\\n')"""
    )
    assert secret not in held, f"{secret[:6]}... is in the page"


def expect_switcher(page, label: str, *, named: bool):
    """The learner reads which model answers in the sidebar of the study screens."""
    goto(page, "start")
    page.wait_for_function(
        """([label, named]) => {
          const pill = document.querySelector('[data-testid=model-switcher]')
          return !!pill && pill.ariaLabel.includes(label) === named
        }""",
        arg=[label, named],
        timeout=T,
    )


@pytest.mark.parametrize("browser_name,viewport", PAGES)
def test_models_a_connected_provider_is_shown_edited_and_removed(
    launch, host, model, run_dir, browser_name, viewport  # noqa: F811
):
    """The learner connects a provider with a key, renames it and removes it."""
    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=viewport, route="settings/models")
    fill_provider(page, label=LABEL, endpoint=model.endpoint, key=CANARY_KEY)
    row = connected(page, LABEL)
    row.locator("[data-testid=provider-active]").wait_for(timeout=T)
    row.locator("[data-testid=provider-key-state][data-has-key=true]").wait_for(timeout=T)
    assert_not_on_page(page, CANARY_KEY)
    shot(page, run_dir, f"models-connected-{browser_name}-{viewport[0]}")
    if viewport[0] > 800:
        expect_switcher(page, LABEL, named=True)
        goto(page, "settings/models")
        row = show_provider(page, LABEL)
        row.wait_for(timeout=T)

    # Editing shows no stored key, and saving with the field empty keeps it.
    provider_id = row.get_attribute("data-id")
    row.locator("[data-testid=provider-edit]").click()
    key_field = page.locator("[data-testid=provider-key]")
    key_field.wait_for(timeout=T)
    assert key_field.get_attribute("type") == "password" and key_field.input_value() == ""
    page.locator("[data-testid=provider-label]").fill(RENAMED)
    page.locator("[data-testid=provider-save-test]").click()
    row = connected(page, RENAMED)
    row.locator("[data-testid=provider-key-state][data-has-key=true]").wait_for(timeout=T)
    assert row.get_attribute("data-id") == provider_id
    assert page.locator("[data-testid=provider-row]").count() == 1
    assert_not_on_page(page, CANARY_KEY)

    row.locator("[data-testid=provider-remove]").click()
    page.locator("[data-testid=provider-remove-cancel]").click()
    page.locator("[data-testid=provider-remove-confirm]").wait_for(state="hidden", timeout=T)
    assert row.count() == 1
    row.locator("[data-testid=provider-remove]").click()
    page.locator("[data-testid=provider-remove-confirm]").click()
    page.locator("[data-testid=provider-row]").wait_for(state="detached", timeout=T)
    settle(page)
    goto(page, "settings/models")
    # The buttons are enabled once the settings have been read.
    page.locator("[data-testid=add-preset]:not([disabled])").first.wait_for(timeout=T)
    assert page.locator("[data-testid=provider-row]").count() == 0, "the removed provider came back"
    shot(page, run_dir, f"models-removed-{browser_name}-{viewport[0]}")
    guard.check("settings models")
    ctx.close()


def export_backup(page, host):
    """The learner downloads a backup and reads the name of the file."""
    page.locator("[data-testid=backup-export]").click()
    page.locator("[data-testid=data-message]", has_text="fixture-backup.json").wait_for(timeout=T)
    saved = json.loads((host.data / "fixture-backup.json").read_text(encoding="utf-8"))
    assert saved["format"].startswith("atlas"), sorted(saved)


def field(page, name: str):
    return page.locator(f"[data-testid=sync-field-{name}]")


def expect_type(page, kind: str, *names: str):
    for name in names:
        field(page, name).wait_for(timeout=T)
        assert field(page, name).get_attribute("type") == kind, f"{name} is not a {kind} field"


@pytest.mark.parametrize("browser_name,viewport", PAGES)
def test_data_a_backup_is_named_and_the_sync_form_hides_its_secrets(launch, host, run_dir, browser_name, viewport):
    """The learner saves a backup and looks at what connecting a bucket would ask for."""
    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=viewport, route="settings/data")
    # The answer to "check the bucket" is given in the browser: no bucket is contacted.
    page.route(
        "**/invoke/sync_test",
        lambda r: r.fulfill(
            status=200, content_type="application/json", body=json.dumps({"ok": {"code": None, "vault": "none"}})
        ),
    )
    page.locator("[data-testid=sync-status][data-state=off]").wait_for(timeout=T)
    export_backup(page, host)
    shot(page, run_dir, f"data-exported-{browser_name}-{viewport[0]}")

    page.locator("[data-testid=sync-access]").click()
    page.locator("[data-testid=sync-form][data-step=access]").wait_for(timeout=T)
    expect_type(page, "text", "endpoint", "bucket", "region", "access_key_id")
    expect_type(page, "password", "secret_access_key")
    field(page, "endpoint").fill("https://storage.invalid")
    field(page, "bucket").fill("notes")
    field(page, "access_key_id").fill("AKIDFIXTURE")
    field(page, "secret_access_key").fill(SECRET)
    shot(page, run_dir, f"data-sync-access-{browser_name}-{viewport[0]}")
    page.locator("[data-testid=sync-check]").click()
    page.locator("[data-testid=sync-form][data-step=passphrase]").wait_for(timeout=T)
    expect_type(page, "password", "passphrase", "repeat")
    page.keyboard.press("Escape")
    page.wait_for_function("() => !document.querySelector('[data-testid=sync-sheet]').open", timeout=T)
    assert_not_on_page(page, SECRET)
    page.locator("[data-testid=sync-status][data-state=off]").wait_for(timeout=T)
    guard.check("settings data")
    ctx.close()


def release_switch(page):
    return page.locator("[data-testid=updates-auto]")


def expect_switch(page, on: bool):
    """The learner sees the switch once the stored choice has been read (disabled until then)."""
    state = f"[data-testid=updates-auto][aria-checked={str(on).lower()}]:not([disabled])"
    page.locator(state).wait_for(timeout=T)


def read_what_leaves(page):
    """The learner reads who gets their data: the provider, the bucket, GitHub and nobody else."""
    page.locator("[data-testid=privacy-lead]", has_text=f"Your questions go to {LABEL}").wait_for(timeout=T)
    main = page.locator("#settings-main")
    for line in (
        "What leaves this device",
        "To the model you connect",
        f"Now: {LABEL}.",
        "To your own bucket",
        "Now: off.",
        "To GitHub",
        "which version is the newest",
        "To us",
        f"Crastum {VERSION}",
    ):
        assert line in main.inner_text(), f"not said: {line}"


def read_licences(page):
    page.locator("[data-setting=licences] button").click()
    licences = page.locator("[data-testid=licences]")
    licences.wait_for(timeout=T)
    assert licences.locator("li").count() > 10
    assert re.search(r"svelte\s*MIT", licences.inner_text()), licences.inner_text()[:200]


@pytest.mark.parametrize("browser_name,viewport", PAGES)
def test_privacy_says_what_leaves_and_keeps_the_release_switch(
    launch, host, host_factory, open_model, run_dir, browser_name, viewport
):
    """The learner reads Privacy & About, checks for a release and turns the automatic check off."""
    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=viewport)
    connect_model(page, open_model, label=LABEL)
    goto(page, "settings/privacy")
    read_what_leaves(page)
    read_licences(page)
    page.locator("[data-testid=updates-check]").click()
    page.locator("#settings-main", has_text="You have the newest version").wait_for(timeout=T)
    expect_switch(page, True)
    release_switch(page).click()
    expect_switch(page, False)
    shot(page, run_dir, f"privacy-{browser_name}-{viewport[0]}")
    guard.check("settings privacy")

    host = restart(ctx, host, host_factory)
    ctx, page, guard = open_desktop(launch(browser_name), host, viewport=viewport, route="settings/privacy")
    expect_switch(page, False)
    shot(page, run_dir, f"privacy-restarted-{browser_name}-{viewport[0]}")
    guard.check("settings privacy after a restart")
    ctx.close()

"""Settings (D6): the rail and the narrow list, switches and segmented controls, shortcuts, the
language, search, AI & Tutor in the web demo, Data with storage status, export, import with
conflict options, and the failure test of Advanced."""

from __future__ import annotations

import json
import re

import pytest

from support import (
    BROWSERS,
    VIEWPORTS,
    active,
    current_route,
    goto,
    horizontal_overflow,
    open_app,
    run_axe,
    shot,
    visible_toggles,
    wait_settled,
)

BACKUP = "[data-testid=backup-file]"
SECTIONS = ("models", "interface", "data", "privacy", "advanced")


def params(*browsers):
    return [pytest.param(b, id=b, marks=pytest.mark.xdist_group(b)) for b in browsers]


def settings(launch, origin, browser_name, route="settings/interface", viewport=(1440, 900), **kw):
    touch = kw.pop("touch", viewport[0] < 800)
    return open_app(launch(browser_name), origin, viewport=viewport, route=route, touch=touch, **kw)


# Stage 02: preferences are part of the learner's data in the store (atlas.store); the theme is
# also kept by the window itself for the first paint (atlas.demo.theme).
PREF = {"grid": "grid", "mode": "mode", "skills.off": "skills_off", "theme": "theme"}
STORED_JS = """([key, local]) => {
  if (local) return localStorage.getItem('atlas.demo.theme');
  const raw = localStorage.getItem('atlas.store');
  const prefs = raw ? JSON.parse(raw).preferences : {};
  return key in prefs ? JSON.stringify(prefs[key]) : null }"""


def stored(page, key, local=None):
    """The saved value as JSON text (None when it was never set); the theme as the window keeps it."""
    return page.evaluate(STORED_JS, [PREF[key], key == "theme" if local is None else local])


def until_stored(page, key, want):
    """Store writes finish after the click: waits for the saved value."""
    for _ in range(50):
        if stored(page, key, local=False) == want:
            return
        page.wait_for_timeout(100)
    assert stored(page, key, local=False) == want


def backup_file(page, prefs: dict | None = None, *, version=6, data: dict | None = None) -> dict:
    """A backup of the data in this browser with other preferences (an export from another device)."""
    store = json.loads(page.evaluate("localStorage.getItem('atlas.store')"))
    body = {k: v for k, v in store.items() if k not in ("format", "version")}
    if prefs is not None:
        body["preferences"] = prefs
    body.update(data or {})
    text = json.dumps({"format": "atlas-web-backup", "version": version, "exported_utc": 1797466000000, "data": body})
    return {"name": "backup.json", "mimeType": "application/json", "buffer": text.encode()}


def downloaded(dl) -> dict:
    return json.loads(open(dl.value.path(), encoding="utf-8").read())


def focused_row(page) -> str:
    """Title of the Row whose cover button has focus ('' when focus is elsewhere)."""
    return page.evaluate(
        """() => { const e = document.activeElement; const id = e && e.getAttribute('aria-labelledby');
        const t = id && document.getElementById(id); return t ? t.textContent.trim() : '' }"""
    )


def msg(page) -> str:
    return page.locator("[data-testid=data-message]").inner_text().strip()


def to_section(page, tab):
    """Another section without a reload: the rail, or the list of a narrow window."""
    rail = page.get_by_test_id(f"settings-nav-{tab}")
    if rail.is_visible():
        rail.click()
    else:
        page.get_by_test_id("settings-up").click()
        page.get_by_test_id(f"settings-home-{tab}").click()
    page.locator(f"[data-testid=settings-section][data-section={tab}]").wait_for()


def failure_test(page):
    """The button that simulates a failed save (Settings > Advanced)."""
    return page.get_by_role("region", name="Diagnostics").get_by_role("button")


def heading(page) -> str:
    # The page behind the window keeps its own, inert.
    return page.locator("h1[data-page-heading]:not([inert] *)").inner_text().strip()


# ---------------------------------------------------------------- interface


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_interface_uses_switches_and_segmented_controls(launch, origin, shots, browser_name):
    ctx, page, guard = settings(launch, origin, browser_name)
    try:
        # No chevron rows: a switch for the grid, segmented controls for the choices.
        assert page.locator("[data-testid=settings-section] .row").count() == 0
        grid = page.get_by_role("switch", name="Graph grid")
        assert grid.get_attribute("aria-checked") == "true"
        grid.click()
        assert grid.get_attribute("aria-checked") == "false"
        until_stored(page, "grid", "false")
        mode = page.get_by_role("radiogroup", name="Lesson mode")
        mode.get_by_role("radio", name="Solo").click()
        assert mode.get_by_role("radio", name="Solo").get_attribute("aria-checked") == "true"
        until_stored(page, "mode", '"solo"')
        page.reload(wait_until="load")
        goto(page, origin, "settings/interface")
        assert page.get_by_role("switch", name="Graph grid").get_attribute("aria-checked") == "false"
        assert (
            page.get_by_role("radiogroup", name="Lesson mode").get_by_role("radio", name="Solo").get_attribute("aria-checked")
            == "true"
        )
        # The theme control keeps working.
        theme = page.get_by_role("radiogroup", name="Theme")
        theme.get_by_role("radio", name="Light").click()
        assert stored(page, "theme") == "light"
        until_stored(page, "theme", '"light"')
        # The button of the sidebar and this control stay in step, both ways.
        page.keyboard.press("Escape")
        button = page.get_by_test_id("theme-toggle")
        assert button.get_attribute("aria-label") == "Switch to the dark theme"
        button.click()
        page.get_by_test_id("nav-settings").click()
        assert theme.get_by_role("radio", name="Dark").get_attribute("aria-checked") == "true"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_shortcuts_grid_on_desktop(launch, origin, shots, browser_name):
    ctx, page, guard = settings(launch, origin, browser_name)
    try:
        grid = page.locator("[data-testid=shortcuts]")
        assert grid.is_visible()
        items = grid.locator(".item")
        assert items.count() == 10
        texts = [i.inner_text().replace("\n", " ") for i in items.all()]
        assert any("Search" in t and "Ctrl" in t and "K" in t for t in texts), texts
        assert any("New topic" in t and "Alt" in t for t in texts), texts
        assert any("Keyboard shortcuts" in t and "?" in t for t in texts), texts
        assert any("Open Settings" in t and "Ctrl" in t and "," in t for t in texts), texts
        # One aligned list: names share their left edge and the keys their right edge.
        # Read in one call: the screen may still be moving into place.
        boxes = items.evaluate_all(
            """els => els.map(e => { const r = e.getBoundingClientRect(); const k = e.querySelector('kbd').getBoundingClientRect();
              return { x: r.x, right: k.right } })"""
        )
        assert max(b["x"] for b in boxes) - min(b["x"] for b in boxes) < 1, boxes
        assert max(b["right"] for b in boxes) - min(b["right"] for b in boxes) < 1, boxes
        assert grid.locator("kbd kbd").first.is_visible()
        shot(page, shots / f"settings/{browser_name}-interface.png", guard)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params("chromium", "webkit"))
def test_shortcuts_hidden_on_touch(launch, origin, browser_name):
    ctx, page, guard = settings(launch, origin, browser_name, viewport=(393, 873))
    try:
        assert page.evaluate("matchMedia('(pointer: coarse)').matches")
        assert not page.locator("[data-testid=shortcuts]").is_visible()
        assert page.locator("kbd:visible").count() == 0
        assert page.get_by_role("heading", name="Keyboard shortcuts").count() == 0 or not page.get_by_role(
            "heading", name="Keyboard shortcuts"
        ).is_visible()
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- the rail, the list and Escape


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_the_window_opens_over_the_page_and_returns_to_it(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="lab/ohm")
    try:
        sidebar = page.get_by_test_id("sidebar")
        rail = page.get_by_test_id("settings-rail")
        for leave in ("cross", "Escape"):
            page.get_by_test_id("nav-settings").click()
            rail.wait_for()
            assert sidebar.evaluate("e => e.inert"), "the sidebar stays behind the window"
            # The first visit opens AI & Tutor; Settings then remembers the section.
            assert active(page)["inDialog"] and heading(page) == ("AI & Tutor" if leave == "cross" else "Privacy & About"), active(page)
            # A section of the rail: the page changes and one entry is current.
            page.get_by_test_id("settings-nav-privacy").click()
            # The entry stays, so the focus stays on it (as on a tab).
            assert heading(page) == "Privacy & About" and active(page)["testid"] == "settings-nav-privacy", active(page)
            assert rail.locator("[aria-current=page]").count() == 1
            if leave == "cross":
                page.get_by_test_id("settings-close").click()
            else:
                page.keyboard.press("Escape")
            page.wait_for_function("document.querySelector('[data-testid=shell]').dataset.route === 'lab/ohm'")
            assert not rail.is_visible() and page.get_by_test_id("nav-lab").is_visible()
            page.wait_for_function("document.activeElement?.dataset.testid === 'nav-settings'", timeout=2000)
        # A reload inside Settings keeps the way back.
        page.get_by_test_id("nav-settings").click()
        rail.wait_for()
        page.reload()
        rail.wait_for()
        page.get_by_test_id("settings-close").click()
        page.wait_for_function("document.querySelector('[data-testid=shell]').dataset.route === 'lab/ohm'")
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_ctrl_comma_opens_settings_and_escape_keeps_typed_text(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="start")
    try:
        field = page.get_by_test_id("start-input")
        field.focus()
        page.keyboard.press("Control+,")
        page.get_by_test_id("settings-rail").wait_for()
        assert heading(page) == "AI & Tutor"
        # "/" goes to the filter; Escape empties it first and only then leaves.
        page.keyboard.press("/")
        assert active(page)["testid"] == "settings-filter", active(page)
        page.keyboard.type("grid")
        page.keyboard.press("Escape")
        assert page.get_by_test_id("settings-filter").input_value() == ""
        assert current_route(page).startswith("settings")
        page.keyboard.press("Escape")
        page.get_by_test_id("settings-window").wait_for(state="detached")
        assert current_route(page) == "start"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_narrow_list_shows_real_state_and_goes_back_up(launch, origin, browser_name):
    ctx, page, guard = settings(launch, origin, browser_name, route="settings/home", viewport=(393, 873))
    try:
        lines = {tab: page.get_by_test_id(f"settings-home-{tab}").inner_text() for tab in SECTIONS}
        assert "Dark · English · Guided" in lines["interface"], lines
        assert "4 topics" in lines["data"], lines
        assert "Offline tutor" in lines["models"], lines
        assert "v0.1.0" in lines["privacy"], lines
        page.get_by_test_id("settings-home-interface").click()
        assert heading(page) == "Appearance & Language" and active(page)["heading"], active(page)
        page.get_by_role("radiogroup", name="Lesson mode").get_by_role("radio", name="Solo").click()
        # The way up is a button; Escape does the same, then leaves Settings.
        page.get_by_test_id("settings-up").click()
        page.wait_for_function("document.activeElement?.dataset.testid === 'settings-home-interface'")
        assert "Solo" in page.get_by_test_id("settings-home-interface").inner_text()
        page.keyboard.press("Enter")
        assert heading(page) == "Appearance & Language"
        page.keyboard.press("Escape")
        page.wait_for_function("document.activeElement?.dataset.testid === 'settings-home-interface'")
        page.keyboard.press("Escape")
        page.get_by_test_id("settings-window").wait_for(state="detached")
        assert current_route(page) == "start"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- language


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_language_switches_at_once_and_is_kept(launch, origin, browser_name):
    ctx, page, guard = settings(launch, origin, browser_name)
    try:
        lang = lambda: page.evaluate("document.documentElement.lang")
        choice = page.locator("[data-setting=language] select")
        assert lang() == "en" and heading(page) == "Appearance & Language"
        # Each language is named in its own words, so the names are the same in both catalogs.
        choice.select_option(label="\u0420\u0443\u0441\u0441\u043a\u0438\u0439")
        page.wait_for_function("() => document.documentElement.lang === 'ru'")
        page.wait_for_function(
            "() => (JSON.parse(localStorage.getItem('atlas.store')).preferences.locale) === 'ru'"
        )
        page.reload(wait_until="load")
        goto(page, origin, "settings/interface")
        page.wait_for_function("() => document.documentElement.lang === 'ru'")
        assert choice.input_value() == "ru"
        choice.select_option(label="English")
        page.wait_for_function("() => document.documentElement.lang === 'en'")
        assert heading(page) == "Appearance & Language"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- search


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_filter_and_ctrl_k_reach_a_setting_and_mark_it(launch, origin, browser_name):
    ctx, page, guard = settings(launch, origin, browser_name, route="settings/models")
    try:
        row = page.locator("[data-setting=grid]")
        flashed = "() => document.activeElement?.dataset.setting === 'grid' && document.activeElement.hasAttribute('data-flash')"
        # The rail filter, keyboard only.
        page.keyboard.press("/")
        page.keyboard.type("grid")
        page.keyboard.press("Enter")
        page.wait_for_function(flashed)
        assert heading(page) == "Appearance & Language"
        page.wait_for_function("() => !document.querySelector('[data-setting=grid]').hasAttribute('data-flash')")

        # Ctrl+K from another area.
        goto(page, origin, "lab/ohm")
        page.keyboard.press("Control+k")
        page.get_by_role("dialog", name="Search").wait_for(state="visible")
        page.keyboard.type("graph grid")
        page.keyboard.press("Enter")
        page.wait_for_function(flashed)
        assert current_route(page) == "settings/interface" and row.is_visible()

        # Escape on a result clears the filter and gives the field its focus back.
        page.get_by_test_id("settings-filter").fill("grid")
        page.keyboard.press("ArrowDown")
        assert active(page)["testid"] == "rail-result", active(page)
        page.keyboard.press("Escape")
        page.wait_for_function("() => document.activeElement?.dataset.testid === 'settings-filter' && document.activeElement.value === ''")
        assert current_route(page) == "settings/interface"

        # Nothing found says so.
        page.get_by_test_id("settings-filter").fill("qqqq")
        assert page.get_by_test_id("rail-result").count() == 0
        assert "Nothing found" in page.get_by_test_id("settings-rail").inner_text()
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- privacy


@pytest.mark.parametrize("browser_name", params("chromium", "firefox"))
def test_privacy_says_what_leaves_and_lists_licences(launch, origin, browser_name):
    ctx, page, guard = settings(launch, origin, browser_name, route="settings/privacy")
    try:
        lead = page.get_by_test_id("privacy-lead").inner_text()
        assert "browser demo" in lead and "Nothing goes to us." in lead, lead
        more = page.get_by_role("button", name="Third-party list")
        assert more.get_attribute("aria-expanded") == "false" and page.get_by_test_id("licences").count() == 0
        more.focus()
        page.keyboard.press("Enter")
        assert more.get_attribute("aria-expanded") == "true"
        assert page.get_by_test_id("licences").locator("li").count() > 10
        assert not horizontal_overflow(page)
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- models


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("viewport", [(1440, 900), (393, 873)], ids=["desktop", "phone"])
def test_models_web_note_and_skills_row(launch, origin, shots, browser_name, viewport):
    # Stage 05: models work in the desktop app; the web demo says so in one line and has no
    # provider, key or slot controls (the local tutor answers in the browser).
    ctx, page, guard = settings(launch, origin, browser_name, route="settings/models", viewport=viewport)
    try:
        note = page.locator("[data-testid=models-web-note]")
        note.wait_for()
        assert note.inner_text() == (
            "Models work in the desktop app. Here the local tutor answers in your browser, and nothing is sent anywhere."
        )
        panel = page.locator("[data-testid=settings-section]")
        assert panel.locator("input, select, textarea, [role=switch]").count() == 0, "no model controls in the web demo"
        for testid in ("add-preset", "provider-row", "detected-card", "models-advanced", "slot-strong", "keyring-toggle", "meter-session-total"):
            assert page.locator(f"[data-testid={testid}]").count() == 0, testid
        rows = panel.locator(".row")
        assert rows.count() == 1
        shot(page, shots / f"settings/{browser_name}-{viewport[0]}-models.png", guard)
        page.get_by_role("button", name="Manage skills").click()
        page.locator("[data-testid=shell][data-route^=skills]").wait_for()
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- data


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_data_status_export_and_diagnostics_section(launch, origin, shots, browser_name):
    ctx, page, guard = settings(launch, origin, browser_name, route="settings/data")
    try:
        # The web demo has no sync and no diagnostics file, and says so.
        headings = page.locator("[data-testid=settings-section] section h2").all_inner_texts()
        assert headings == ["This browser"], headings
        assert "work in the desktop app" in page.get_by_test_id("settings-section").inner_text()
        status = page.locator("[data-testid=storage-status]")
        assert status.get_attribute("data-status") == "saved"
        # Stage 02: the web demo keeps the learner's data in this browser; the status says so and
        # counts what is there (the seeded state: four topics, nine answers, three notes).
        text = status.inner_text()
        assert "Saved in this browser" in text, text
        assert "Topics 4 · Answers 9 · Notes 3 · Checks 0" in text, text
        # The failure test lives in Diagnostics under Advanced, not next to the real import (D25).
        assert page.get_by_role("button", name="Simulate failed save").count() == 0
        goto(page, origin, "settings/advanced")
        assert failure_test(page).inner_text() == "Simulate failed save"

        goto(page, origin, "settings/interface")
        page.get_by_role("switch", name="Graph grid").click()
        until_stored(page, "grid", "false")
        goto(page, origin, "settings/data")
        with page.expect_download() as dl:
            page.get_by_role("button", name="Download backup").click()
        name = dl.value.suggested_filename
        assert re.fullmatch(r"crastum-backup-\d{4}-\d{2}-\d{2}\.json", name), name
        data = downloaded(dl)
        assert data["format"] == "atlas-web-backup" and data["version"] == 6
        assert data["data"]["preferences"]["grid"] is False
        assert len(data["data"]["notes"]) == 3 and len(data["data"]["threads"]) == 4
        assert msg(page) == f"Backup saved as {name}."
        shot(page, shots / f"settings/{browser_name}-data.png", guard)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_import_conflict_options(launch, origin, shots, browser_name):
    ctx, page, guard = settings(launch, origin, browser_name, route="settings/interface")
    try:
        page.get_by_role("switch", name="Graph grid").click()  # current: grid off
        until_stored(page, "grid", "false")
        goto(page, origin, "settings/data")
        incoming = {"grid": True, "mode": "solo", "skills_off": ["hint"]}

        # Keep current: nothing changes. (A real click focuses the button before the file picker opens.)
        page.get_by_role("button", name="Import backup").focus()
        page.set_input_files(BACKUP, files=[backup_file(page, incoming)])
        dlg = page.get_by_role("dialog", name="Import backup")
        dlg.wait_for(state="visible")
        wait_settled(page)
        assert "Conflicts: 1" in dlg.inner_text()
        # Both sides are shown before anything changes.
        assert "Topics 4" in dlg.get_by_test_id("preview-current").inner_text()
        assert "Topics 4" in dlg.get_by_test_id("preview-incoming").inner_text()
        assert active(page)["text"] == "Keep current"
        shot(page, shots / f"settings/{browser_name}-import-conflict.png", guard)
        dlg.get_by_role("button", name="Keep current").click()
        dlg.wait_for(state="hidden")
        assert msg(page) == "Kept the current data."
        assert stored(page, "grid") == "false" and stored(page, "mode") is None
        assert active(page)["text"] == "Import backup"

        # Merge: the current grid wins, missing items are added.
        page.set_input_files(BACKUP, files=[backup_file(page, incoming)])
        dlg.wait_for(state="visible")
        wait_settled(page)
        dlg.get_by_role("button", name="Merge").click()
        dlg.wait_for(state="hidden")
        assert msg(page) == "Backup merged."
        assert stored(page, "grid") == "false" and stored(page, "mode") == '"solo"'
        assert stored(page, "skills.off") == '["hint"]'

        # Replace: the backup wins.
        page.set_input_files(BACKUP, files=[backup_file(page, {"grid": True, "theme": "light"})])
        dlg.wait_for(state="visible")
        wait_settled(page)
        dlg.get_by_role("button", name="Replace with backup").click()
        dlg.wait_for(state="hidden")
        assert msg(page) == "Backup restored in place of the current data."
        assert stored(page, "grid") == "true"
        page.wait_for_function("() => document.documentElement.getAttribute('data-theme') === 'light'")
        assert stored(page, "skills.off") is None, "keys the backup does not hold go back to defaults"
        assert stored(page, "mode") is None
        goto(page, origin, "settings/interface")
        assert (
            page.get_by_role("radiogroup", name="Lesson mode").get_by_role("radio", name="Guided").get_attribute("aria-checked")
            == "true"
        )
        goto(page, origin, "skills/1")
        assert page.get_by_role("switch", name="Use Progressive hints").get_attribute("aria-checked") == "true"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_backup_from_a_fresh_device_imports_again(launch, origin, browser_name):
    ctx, page, guard = settings(launch, origin, browser_name, route="settings/data", seeded=False)
    try:
        with page.expect_download() as dl:
            page.get_by_role("button", name="Download backup").click()
        raw = open(dl.value.path(), "rb").read()
        data = json.loads(raw)
        assert data["data"]["preferences"] == {} and data["data"]["threads"] == [], "a fresh device exports empty data"
        page.get_by_role("button", name="Import backup").focus()
        page.set_input_files(BACKUP, files=[{"name": "own.json", "mimeType": "application/json", "buffer": raw}])
        dlg = page.get_by_role("dialog", name="Import backup")
        dlg.wait_for(state="visible")
        assert "No conflicts" in dlg.inner_text()
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_backup_holds_the_current_theme_after_an_import(launch, origin, browser_name):
    ctx, page, guard = settings(launch, origin, browser_name, route="settings/data")
    try:
        page.get_by_role("button", name="Import backup").focus()
        page.set_input_files(BACKUP, files=[backup_file(page, {"theme": "light"})])
        dlg = page.get_by_role("dialog", name="Import backup")
        dlg.wait_for(state="visible")
        wait_settled(page)
        assert "No conflicts" in dlg.inner_text()
        dlg.get_by_role("button", name="Merge").click()
        dlg.wait_for(state="hidden")
        page.wait_for_function("() => document.documentElement.getAttribute('data-theme') === 'light'")
        to_section(page, "interface")
        page.get_by_role("radiogroup", name="Theme").get_by_role("radio", name="Dark").click()
        until_stored(page, "theme", '"dark"')
        to_section(page, "data")
        with page.expect_download() as dl:
            page.get_by_role("button", name="Download backup").click()
        assert downloaded(dl)["data"]["preferences"]["theme"] == "dark"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params("chromium", "firefox"))
def test_failed_save_keeps_keyboard_focus(launch, origin, browser_name):
    ctx, page, guard = settings(launch, origin, browser_name, route="settings/advanced")
    try:
        sim = failure_test(page)
        sim.focus()
        page.keyboard.press("Enter")
        page.locator("[data-testid=toasts] [role=alert] [data-testid=toast]").wait_for()
        assert active(page)["text"] == "Retry save", active(page)
        page.keyboard.press("Enter")
        page.wait_for_function("() => document.activeElement?.textContent.trim() === 'Simulate failed save'")
        # Retry from the status row of Data: focus moves to the status, not to the page.
        page.keyboard.press("Enter")
        page.get_by_test_id("settings-nav-data").focus()
        page.keyboard.press("Enter")
        page.locator("[data-testid=storage-status][data-status=failed]").wait_for()
        page.locator("[data-testid=storage-status]").get_by_role("button", name="Retry save").focus()
        page.keyboard.press("Enter")
        page.locator("[data-testid=storage-status][data-status=saved]").wait_for()
        assert active(page)["testid"] == "storage-status", active(page)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_import_without_conflict_and_invalid_files(launch, origin, browser_name):
    ctx, page, guard = settings(launch, origin, browser_name, route="settings/data")
    try:
        page.set_input_files(BACKUP, files=[backup_file(page, {"mode": "solo"})])
        dlg = page.get_by_role("dialog", name="Import backup")
        dlg.wait_for(state="visible")
        wait_settled(page)
        assert "No conflicts." in dlg.inner_text()
        dlg.get_by_role("button", name="Merge").click()
        dlg.wait_for(state="hidden")
        assert stored(page, "mode") == '"solo"'

        # Stage 02: a backup is checked whole with the same rules as every write; any entry this
        # version cannot read refuses the file, and nothing changes. An oversized file is
        # `not_backup` as on the desktop (docs/storage.md); `too_large` is the export limit.
        bad = [
            ({"name": "x.json", "mimeType": "application/json", "buffer": b"not json"}, "Not a Crastum backup"),
            ({"name": "x.json", "mimeType": "application/json", "buffer": b'{"hello": 1}'}, "Not a Crastum backup"),
            (backup_file(page, {"grid": "yes", "mode": 7}), "Not a Crastum backup"),
            (backup_file(page, {"mode": "solo", "unknown": 1}), "Not a Crastum backup"),
            (backup_file(page, {"grid": True}, version=99), "Saved by a newer Crastum"),
            ({"name": "big.json", "mimeType": "application/json", "buffer": b" " * (16 * 1024 * 1024 + 1)}, "too large"),
        ]
        before = page.evaluate("localStorage.getItem('atlas.store')")
        # Each refusal is a new message: count changes of the message line.
        page.locator("[data-testid=data-message]").evaluate(
            """e => { window.__msgs = []; new MutationObserver(() => window.__msgs.push(e.textContent))
              .observe(e, { childList: true, characterData: true, subtree: true }) }"""
        )
        for file, fragment in bad:
            seen = page.evaluate("window.__msgs.length")
            page.set_input_files(BACKUP, files=[file])
            try:
                page.wait_for_function(
                    "([n, f]) => window.__msgs.slice(n).some(m => m.includes(f))", arg=[seen, fragment], timeout=5000
                )
            except Exception:
                raise AssertionError(f"{fragment!r}: {msg(page)!r}")
            assert "changed" in msg(page) or "written" in msg(page), msg(page)
            assert page.get_by_role("dialog", name="Import backup").is_hidden()
        assert page.evaluate("localStorage.getItem('atlas.store')") == before
        assert stored(page, "grid") is None
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("viewport", [(1440, 900), (393, 873)], ids=["desktop", "phone"])
def test_failed_save_status_toast_and_navigation_stays_reachable(launch, origin, shots, browser_name, viewport):
    ctx, page, guard = settings(launch, origin, browser_name, route="settings/advanced", viewport=viewport)
    try:
        w, h = viewport
        page.get_by_role("button", name="Simulate failed save").click()
        toast = page.locator("[data-testid=toasts] [role=alert] [data-testid=toast]")
        toast.wait_for(state="visible")
        wait_settled(page)
        assert "Could not save" in toast.inner_text()
        to_section(page, "data")
        assert page.locator("[data-testid=storage-status]").get_attribute("data-status") == "failed"
        assert "Not saved" in page.locator("[data-testid=storage-status]").inner_text()

        # D6, I14: the toast never covers navigation.
        t = toast.bounding_box()
        hdr = page.get_by_test_id("settings-header").bounding_box()
        assert t["y"] >= hdr["y"] + hdr["height"], "toast covers the header"
        assert t["y"] + t["height"] <= h - 8
        if w >= 960:
            sb = page.get_by_test_id("settings-rail").bounding_box()
            assert t["x"] >= sb["x"] + sb["width"], f"toast covers the sections {t} {sb}"
        btn = page.get_by_test_id("settings-close").bounding_box()
        cx, cy = btn["x"] + btn["width"] / 2, btn["y"] + btn["height"] / 2
        hit = page.evaluate("([x, y]) => document.elementFromPoint(x, y).closest('button')?.dataset.testid", [cx, cy])
        assert hit == "settings-close", f"the way out is covered: {hit}"
        shot(page, shots / f"settings/{browser_name}-{w}-save-failed.png", guard)

        # A change made while saving fails stays in the window and in a backup.
        # Navigate inside the app: a reload would end the simulation. (Stage 02: the simulation
        # covers what the window keeps itself, the theme; the learner's data has its own errors.)
        to_section(page, "interface")
        page.get_by_role("radiogroup", name="Theme").get_by_role("radio", name="Light").click()
        assert stored(page, "theme") != "light", "theme must not be written while saving is simulated"
        assert page.evaluate("document.documentElement.getAttribute('data-theme')") == "light"
        to_section(page, "data")
        with page.expect_download() as dl:
            page.get_by_role("button", name="Download backup").click()
        assert downloaded(dl)["data"]["preferences"]["theme"] == "light"

        # Retry from the toast.
        page.locator("[data-testid=toasts]").get_by_role("button", name="Retry").click()
        page.locator("[data-testid=storage-status][data-status=saved]").wait_for()
        assert stored(page, "theme") == "light"
        assert "Saved on this device" in page.locator("[data-testid=toasts] [role=status]").inner_text()
        # Diagnostics offers the test again.
        to_section(page, "advanced")
        assert page.get_by_role("button", name="Simulate failed save").is_visible()
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params("chromium", "firefox"))
def test_retry_button_in_data_tab(launch, origin, browser_name):
    ctx, page, guard = settings(launch, origin, browser_name, route="settings/advanced")
    try:
        page.get_by_role("button", name="Simulate failed save").click()
        page.locator("[data-testid=toasts] [role=alert] [data-testid=toast]").wait_for(state="visible")
        # Diagnostics turns into Retry save; the status row of Data offers it too.
        assert failure_test(page).inner_text() == "Retry save"
        to_section(page, "data")
        retry = page.locator("[data-testid=storage-status]").get_by_role("button", name="Retry save")
        retry.click()
        page.locator("[data-testid=storage-status][data-status=saved]").wait_for()
        assert page.locator("[data-testid=toasts] [role=alert] [data-testid=toast]").count() == 0, "alert toast stays after Retry"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- screenshots, axe, layout


@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("viewport", [(1440, 900), (393, 873)], ids=["desktop", "phone"])
def test_settings_screenshots(launch, origin, shots, theme, viewport):
    ctx, page, guard = settings(launch, origin, "chromium", viewport=viewport, theme=theme, reduced_motion="reduce")
    try:
        for tab in SECTIONS:
            goto(page, origin, f"settings/{tab}")
            wait_settled(page, 200)
            assert not horizontal_overflow(page)
            shot(page, shots / f"settings/{theme}-{viewport[0]}-{tab}.png", guard)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.xdist_group("chromium")
@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("viewport", [(360, 800), (1440, 900)], ids=["360", "1440"])
def test_settings_axe_with_open_layers(launch, origin, theme, viewport):
    ctx, page, guard = settings(launch, origin, "chromium", viewport=viewport, theme=theme, bypass_csp=True)
    try:
        failures = []
        for tab in SECTIONS if viewport[0] >= 960 else ("home", *SECTIONS):
            goto(page, origin, f"settings/{tab}")
            wait_settled(page, 200)
            if run_axe(page):
                failures.append(f"{tab}: {run_axe(page)}")
        # The web demo has no provider sheet any more (models work in the desktop app).

        goto(page, origin, "settings/data")
        page.set_input_files(BACKUP, files=[backup_file(page, {"grid": True})])
        page.get_by_role("dialog", name="Import backup").wait_for(state="visible")
        wait_settled(page)
        if run_axe(page):
            failures.append(f"import dialog: {run_axe(page)}")
        page.keyboard.press("Escape")
        page.get_by_role("dialog", name="Import backup").wait_for(state="hidden")

        page.keyboard.press("Control+k")
        page.get_by_role("dialog", name="Search").wait_for(state="visible")
        page.keyboard.type("s")
        wait_settled(page)
        if run_axe(page):
            failures.append(f"palette: {run_axe(page)}")
        page.keyboard.press("Escape")

        goto(page, origin, "settings/advanced")
        page.get_by_role("button", name="Simulate failed save").click()
        page.locator("[data-testid=toasts] [role=alert] [data-testid=toast]").wait_for(state="visible")
        wait_settled(page)
        if run_axe(page):
            failures.append(f"failed state: {run_axe(page)}")
        assert not failures, "\n".join(failures)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("viewport", VIEWPORTS, ids=[f"{w}x{h}" for w, h in VIEWPORTS])
def test_settings_routes_fit_every_viewport(launch, origin, browser_name, viewport):
    ctx, page, guard = settings(launch, origin, browser_name, viewport=viewport)
    try:
        for tab in ("home", *SECTIONS):
            goto(page, origin, f"settings/{tab}")
            assert not horizontal_overflow(page), f"settings/{tab}: {horizontal_overflow(page)}"
            assert visible_toggles(page) == 0, "the sidebar is behind the window"
        goto(page, origin, "settings/interface")
        assert page.get_by_role("radiogroup", name="Theme").is_visible()
        guard.check()
    finally:
        ctx.close()

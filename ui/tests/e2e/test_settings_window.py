"""Settings as a window over the app (D-129): the page behind stays, and no way out of Settings
closes the program. `OWN_FRAME` is the desktop window without a system bar: its buttons are drawn by
the page, and a stub of the host records what they ask for."""

import pytest
from support import active, current_route, open_app, shot, wait_settled

OWN_FRAME = """
window.__CRASTUM_OWN_FRAME__ = true;
window.asked = [];
window.__TAURI_INTERNALS__ = {
  metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main', windowLabel: 'main' } },
  transformCallback: () => 0,
  invoke: (cmd) => { window.asked.push(cmd); return cmd.endsWith('is_maximized') ? Promise.resolve(false) : Promise.resolve(null) },
};
"""
SIZES = [(1440, 900), (1024, 640), (768, 1024), (393, 873)]


def own(launch, origin, name, route, viewport=(1440, 900), **kw):
    ctx, page, guard = open_app(launch(name), origin, viewport=viewport, route=route, init_script=OWN_FRAME, **kw)
    return ctx, page, guard


def closed(page) -> bool:
    return any(c.endswith("|close") for c in page.evaluate("window.asked"))


def open_settings(page):
    page.keyboard.press("Control+,")
    page.get_by_test_id("settings-window").wait_for()
    wait_settled(page)


@pytest.mark.parametrize("browser_name", ["chromium", "firefox", "webkit"])
def test_every_way_out_leaves_the_program_open(launch, origin, browser_name):
    ctx, page, guard = own(launch, origin, browser_name, "plan/map")
    try:
        window_cross = page.locator("[data-testid=settings-window] [data-testid=window-controls] .close")
        ways = {
            "the cross of Settings": lambda: page.get_by_test_id("settings-close").click(),
            "the cross of the window": lambda: window_cross.click(),
            "Escape": lambda: page.keyboard.press("Escape"),
            "beside it": lambda: page.mouse.click(60, 500),
        }
        for name, leave in ways.items():
            open_settings(page)
            assert current_route(page).startswith("settings/")
            leave()
            page.get_by_test_id("settings-window").wait_for(state="detached")
            assert current_route(page) == "plan/map", name
            assert not closed(page), f"{name} closed the program"
        # A double click on the cross means Settings too.
        open_settings(page)
        window_cross.dblclick()
        page.get_by_test_id("settings-window").wait_for(state="detached")
        assert not closed(page), "the second press of a double click closed the program"
        # With Settings gone the same cross is the window's again.
        page.wait_for_timeout(750)
        page.locator("[data-testid=header] [data-testid=window-controls] .close").click()
        assert closed(page)
        guard.check("ways out")
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ["chromium", "firefox", "webkit"])
def test_the_page_behind_stays(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, route="start")
    try:
        field = page.get_by_test_id("start-input")
        field.fill("Half a question")
        page.evaluate("document.querySelector('[data-testid=start-input]').mine = true")
        page.get_by_test_id("nav-settings").click()
        dialog = page.get_by_role("dialog", name="Settings")
        dialog.wait_for()
        assert page.evaluate("!!document.querySelector('[data-testid=sidebar]').inert && !!document.getElementById('main').closest('[inert]')")
        for _ in range(30):
            page.keyboard.press("Tab")
            assert active(page)["inDialog"], "Tab left the window"
        page.keyboard.press("Escape")
        dialog.wait_for(state="detached")
        assert field.input_value() == "Half a question"
        assert page.evaluate("document.querySelector('[data-testid=start-input]').mine === true"), "the page was built again"
        page.wait_for_function("document.activeElement?.dataset.testid === 'nav-settings'", timeout=2000)
        guard.check("behind")
    finally:
        ctx.close()


def test_the_name_of_the_window_follows_the_language_and_the_way_back(launch, origin):
    ctx, page, guard = open_app(launch("chromium"), origin, route="practice/review")
    try:
        review = page.title()
        open_settings(page)
        assert page.title() != review
        page.get_by_test_id("settings-nav-interface").click()
        settings = page.title()
        page.locator("[data-setting=language] select").select_option("de")
        page.wait_for_function("(t) => document.title !== t && document.title.includes('Einstellungen')", arg=settings)
        page.keyboard.press("Escape")
        page.wait_for_function("(t) => document.title !== t && !document.title.includes('Einstellungen')", arg=review)
        guard.check("title")
    finally:
        ctx.close()


def test_a_reload_keeps_both(launch, origin):
    ctx, page, guard = open_app(launch("chromium"), origin, route="lab/ohm")
    try:
        open_settings(page)
        page.get_by_test_id("settings-nav-data").click()
        page.reload()
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        assert current_route(page) == "settings/data"
        page.keyboard.press("Escape")
        assert current_route(page) == "lab/ohm"
    finally:
        ctx.close()


@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("size", SIZES)
def test_look(launch, origin, shots, size, theme):
    ctx, page, guard = own(launch, origin, "chromium", "plan/map", viewport=size, theme=theme)
    try:
        open_settings(page)
        window = page.get_by_role("dialog", name="Settings")
        box = window.bounding_box()
        controls = page.locator("[data-testid=settings-window] [data-testid=window-controls]").bounding_box()
        assert controls["y"] + controls["height"] <= box["y"] + 1, "the window's buttons lie on the card"
        assert box["x"] >= 0 and box["x"] + box["width"] <= size[0] and box["y"] + box["height"] <= size[1]
        assert page.evaluate("document.documentElement.scrollWidth") <= size[0]
        shot(page, shots / f"settings-window/{size[0]}-{theme}.png", guard)
    finally:
        ctx.close()

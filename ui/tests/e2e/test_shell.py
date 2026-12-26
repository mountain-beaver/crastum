"""Shell and navigation (docs/stages/D2.md B1–B6, E1, E3, E4)."""

from __future__ import annotations

import pytest

from support import (
    unfold_builtin,
    BROWSERS,
    DRAWER_MAX,
    LANDSCAPE_PHONE_MAX_HEIGHT,
    LESSON_TITLE,
    ROUTES,
    VIEWPORTS,
    active,
    current_route,
    goto,
    horizontal_overflow,
    open_app,
    shot,
    visible_toggles,
    wait_settled,
)


def per_browser(*browsers, viewports=None):
    """Parameters grouped per browser (used by `--dist loadgroup`)."""
    out = []
    for b in browsers:
        for vp in viewports or [None]:
            args = (b, vp) if viewports else (b,)
            name = f"{b}-{vp[0]}x{vp[1]}" if viewports else b
            out.append(pytest.param(*args, id=name, marks=pytest.mark.xdist_group(b)))
    return out


# ---------------------------------------------------------------- route walk (E1)


@pytest.mark.parametrize("browser_name,viewport", per_browser(*BROWSERS, viewports=VIEWPORTS))
def test_route_walk(launch, origin, shots, browser_name, viewport):
    """Every route at every viewport: renders its heading, one sidebar toggle, header height,
    sidebar width, no horizontal overflow, no page errors, no external requests."""
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=viewport)
    w, h = viewport
    try:
        for route, heading in ROUTES.items():
            goto(page, origin, route)
            assert current_route(page) == route
            # Settings are a window: the page behind keeps its heading, inert.
            h1 = page.locator("h1[data-page-heading]:not([inert] *)")
            assert h1.count() == 1, f"{route}: expected one page heading, got {h1.count()}"
            assert h1.inner_text().strip() == heading, f"{route}: heading {h1.inner_text()!r}"
            assert page.locator("h1:not([inert] *)").count() == 1, f"{route}: more than one h1"

            header_h = page.evaluate("document.querySelector('[data-testid=header]').getBoundingClientRect().height")
            want_h = 40 if h <= LANDSCAPE_PHONE_MAX_HEIGHT else 52
            assert abs(header_h - want_h) < 0.5, f"{route}: header height {header_h} != {want_h}"

            toggles = 0 if route.startswith("settings") else 1
            assert visible_toggles(page) == toggles, f"{route}: {visible_toggles(page)} sidebar toggles visible"
            if w > DRAWER_MAX:
                sw = page.evaluate("document.querySelector('[data-testid=sidebar]').getBoundingClientRect().width")
                assert abs(sw - 272) < 0.5, f"{route}: sidebar width {sw}"

            overflow = horizontal_overflow(page)
            assert not overflow, f"{route}: horizontal overflow {overflow}"

            # The header names the page; Skills and Library sit under Settings (D-105).
            # Settings are a window with a bar of its own over the page they were opened from.
            if route.startswith("settings"):
                assert page.get_by_role("dialog", name="Settings").get_by_test_id("settings-close").is_visible(), route
            else:
                crumb = page.locator("[data-testid=header-title]").inner_text().strip()
                section = {"practice": "Review", "plan": "Plan"}.get(route.split("/")[0])
                want = "New topic" if route == "start" else section or heading
                assert crumb == want, f"{route}: header {crumb!r}"
            up = page.locator("[data-testid=header] nav").get_by_role("button", name="Settings")
            assert up.count() == (1 if route.startswith(("skills", "library")) else 0), route
            assert page.locator("[data-testid=theme-toggle]").is_visible()
            guard.check(f"{browser_name} {w}x{h} {route}")
            if browser_name == "chromium":
                shot(page, shots / f"walk/{browser_name}-{w}x{h}-{route.replace('/', '-')}.png", guard)
    finally:
        ctx.close()


# ---------------------------------------------------------------- header (B2)


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_header_crumb_and_theme(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(360, 800), route="skills/0")
    try:
        title = page.locator("[data-testid=header-title]")
        assert title.evaluate("e => getComputedStyle(e).textOverflow") == "ellipsis"
        assert title.evaluate("e => getComputedStyle(e).whiteSpace") == "nowrap"
        assert title.get_attribute("aria-current") == "page"
        page.locator("[data-testid=header] nav").get_by_role("button", name="Settings").click()
        assert current_route(page) == "settings/advanced"
        for name, area in (("Skills", "skills/0"), ("Library", "library/sources")):
            goto(page, origin, "settings/advanced")
            page.get_by_test_id("settings-advanced").get_by_role("button", name=name).click()
            assert current_route(page) == area

        # The theme button says what it does, does it, and the choice survives a reload.
        toggle = page.locator("[data-testid=theme-toggle]")
        assert toggle.get_attribute("aria-label") == "Switch to the light theme"
        toggle.click()
        assert page.evaluate("document.documentElement.dataset.theme") == "light"
        assert toggle.get_attribute("aria-label") == "Switch to the dark theme"
        page.reload()
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        assert page.evaluate("document.documentElement.dataset.theme") == "light"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- keyboard (B4)


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_skip_link(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1280, 720))
    try:
        page.keyboard.press("Tab")
        a = active(page)
        assert a["testid"] == "skip-link", a
        assert a["text"] == "Skip to lesson"
        assert page.locator("[data-testid=skip-link]").is_visible()
        page.keyboard.press("Enter")
        a = active(page)
        assert a["heading"], f"skip link did not move focus to the page heading: {a}"
        assert page.evaluate("location.hash") == ""
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_route_focus_and_tab_focus(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900))
    try:
        nav = page.locator("[data-testid=sidebar]")
        nav.get_by_role("button", name="Map", exact=True).click()
        page.wait_for_function("() => document.querySelector('[data-testid=shell]').dataset.route === 'plan/map'")
        # The screen is a file of its own: its heading takes the focus when it is there.
        page.locator("#main h1[data-page-heading]").wait_for()
        a = active(page)
        assert a["heading"] and a["text"] == "Math for robotics", f"focus after route change: {a}"
        assert page.title() == "Plan · Crastum"

        # View switch by keyboard: focus stays on the switch, the heading is not refocused.
        views = page.get_by_role("radiogroup", name="Plan view")
        views.get_by_role("radio", name="Map").focus()
        page.keyboard.press("ArrowLeft")
        page.wait_for_function("() => document.querySelector('[data-testid=shell]').dataset.route === 'plan/route'")
        a = active(page)
        assert a["role"] == "radio" and a["text"] == "Plan", a
        assert views.get_by_role("radio", name="Plan").get_attribute("aria-checked") == "true"
        page.keyboard.press("End")
        assert current_route(page) == "plan/map"
        assert active(page)["text"] == "Map"
        # By pointer: focus also stays on the switch.
        views.get_by_role("radio", name="Plan").click()
        assert current_route(page) == "plan/route"
        assert active(page)["text"] == "Plan"

        # Each area remembers its tab.
        nav.get_by_role("button", name="Lab", exact=True).click()
        page.locator("[data-preview=solids]").click()
        nav.get_by_role("button", name="Plan", exact=True).click()
        assert current_route(page) == "plan/route"
        nav.get_by_role("button", name="Lab", exact=True).click()
        assert current_route(page) == "lab/solids"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- drawer (B1)


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_drawer_trap_escape_return(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(768, 1024))
    try:
        sidebar = page.locator("[data-testid=sidebar]")
        assert sidebar.get_attribute("data-state") == "closed"
        assert visible_toggles(page) == 1
        toggle = page.locator("[data-testid=header] [data-sidebar-toggle]")
        toggle.click()
        wait_settled(page)
        assert sidebar.get_attribute("data-state") == "open"
        assert page.locator("[data-testid=veil]").is_visible()
        assert visible_toggles(page) == 1, "header toggle and drawer toggle both visible"
        assert active(page)["inSidebar"], f"focus did not move into the drawer: {active(page)}"
        assert sidebar.get_attribute("role") == "dialog" and sidebar.get_attribute("aria-modal") == "true"

        for key in ["Tab"] * 40 + ["Shift+Tab"] * 45:
            page.keyboard.press(key)
            assert active(page)["inSidebar"], f"focus escaped the drawer after {key}: {active(page)}"

        page.keyboard.press("Escape")
        wait_settled(page)
        assert sidebar.get_attribute("data-state") == "closed"
        a = active(page)
        assert a["testid"] == "header-sidebar-toggle", f"focus not returned to the toggle: {a}"

        # Veil click closes as well; choosing a route closes the drawer and focuses the heading.
        toggle.click()
        wait_settled(page)
        page.locator("[data-testid=veil]").click(position={"x": 700, "y": 500})
        wait_settled(page)
        assert sidebar.get_attribute("data-state") == "closed"
        toggle.click()
        wait_settled(page)
        sidebar.locator("[data-testid=nav-plan]").click()
        wait_settled(page)
        assert sidebar.get_attribute("data-state") == "closed"
        assert active(page)["heading"]
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_search_from_drawer_on_touch(launch, origin, browser_name):
    """Search opened from the drawer: a visible close button (no Escape key on phones), the
    scrim closes it too, and focus comes back to the header toggle, not to <body>."""
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(393, 873))
    try:
        toggle = page.locator("[data-testid=header] [data-sidebar-toggle]")
        for close in ("button", "scrim"):
            toggle.click()
            wait_settled(page)
            page.locator("[data-testid=sidebar]").get_by_role("button", name="Search", exact=True).click()
            dlg = page.get_by_role("dialog", name="Search")
            dlg.wait_for(state="visible")
            wait_settled(page)
            if close == "button":
                dlg.locator("[data-layer-close]").click()
            else:
                page.mouse.click(196, 860)
            dlg.wait_for(state="hidden")
            wait_settled(page)
            a = active(page)
            assert a["testid"] == "header-sidebar-toggle", f"focus lost after closing search by {close}: {a}"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_shortcuts_on_non_latin_layout(launch, origin, browser_name):
    """Ctrl/Cmd K and B match the physical key, so they work on a Russian layout as well."""
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900))
    try:
        mod = "Meta" if page.evaluate("/Mac|iPhone|iPad/.test(navigator.platform)") else "Control"
        page.evaluate(
            """(mod) => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'л', code: 'KeyK',
                ctrlKey: mod === 'Control', metaKey: mod === 'Meta', bubbles: true, cancelable: true }))""",
            mod,
        )
        dlg = page.get_by_role("dialog", name="Search")
        dlg.wait_for(state="visible")
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- shortcuts (B5)


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_shortcuts_and_labelled_controls(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900))
    try:
        sidebar = page.locator("[data-testid=sidebar]")
        # Labelled controls exist for every shortcut.
        assert sidebar.get_by_role("button", name="Search", exact=True).is_visible()
        assert sidebar.get_by_role("button", name="New topic", exact=True).is_visible()
        assert page.locator("[data-sidebar-toggle]:visible").count() == 1

        page.locator("body").click(position={"x": 900, "y": 400})
        page.keyboard.press("Control+k")
        dlg = page.get_by_role("dialog", name="Search")
        dlg.wait_for(state="visible")
        assert active(page)["tag"] == "input"
        page.keyboard.type("ohm")
        results = dlg.get_by_role("option")
        assert any("Ohm" in t for t in results.all_inner_texts())
        page.keyboard.press("Escape")
        dlg.wait_for(state="hidden")

        # New topic: the start screen, no dialog and no fixed list of topics (D-68, D-53).
        page.keyboard.press("Alt+n")
        page.wait_for_selector("[data-testid=start]")
        assert page.get_by_role("dialog").count() == 0
        assert sidebar.get_by_role("button", name="Start", exact=True).count() == 0, "Start is not a second nav item"

        assert sidebar.get_attribute("data-state") == "open"
        page.keyboard.press("Control+b")
        wait_settled(page)
        assert sidebar.get_attribute("data-state") == "closed"
        assert visible_toggles(page) == 1
        page.keyboard.press("Control+b")
        wait_settled(page)
        assert sidebar.get_attribute("data-state") == "open"

        # Clicking the labelled controls does the same.
        sidebar.get_by_role("button", name="Search", exact=True).click()
        page.get_by_role("dialog", name="Search").wait_for(state="visible")
        page.keyboard.press("Escape")
        page.get_by_role("dialog", name="Search").wait_for(state="hidden")
        assert active(page)["text"].startswith("Search"), f"focus not returned to Search: {active(page)}"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_search_keyboard_highlight_enter_and_count(launch, origin, browser_name):
    """Ctrl K: Enter opens the first result, Arrow keys move a visible highlight (listbox with
    aria-activedescendant), and the count says "1 topic" in the singular."""
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900))
    try:
        dlg = page.get_by_role("dialog", name="Search")
        status = dlg.locator("p[role=status]")
        field = dlg.get_by_role("combobox")
        options = dlg.get_by_role("option")

        # One match: singular count, Enter opens it without touching the mouse.
        page.keyboard.press("Control+k")
        dlg.wait_for(state="visible")
        page.keyboard.type("harmonic motion")
        assert options.count() == 1, options.all_inner_texts()
        assert status.inner_text() == "1 result", status.inner_text()
        assert options.first.get_attribute("aria-selected") == "true", "the first result is highlighted"
        assert field.get_attribute("aria-activedescendant") == options.first.get_attribute("id")
        page.keyboard.press("Enter")
        dlg.wait_for(state="hidden")
        page.wait_for_function("document.querySelector('[data-testid=shell]').dataset.thread === 't-harmonic'")

        # The calm start: the latest topics and the actions, no count before anything is typed.
        # ArrowDown / ArrowUp move the highlight, Enter opens it.
        page.keyboard.press("Control+k")
        dlg.wait_for(state="visible")
        assert options.count() > 2 and status.inner_text() == "", status.inner_text()

        def highlighted():
            sel = dlg.locator("[role=option][aria-selected=true]")
            assert sel.count() == 1, "exactly one highlighted result"
            assert field.get_attribute("aria-activedescendant") == sel.get_attribute("id")
            return options.evaluate_all("els => els.findIndex(e => e.getAttribute('aria-selected') === 'true')")

        assert highlighted() == 0
        page.keyboard.press("ArrowDown")
        page.keyboard.press("ArrowDown")
        assert highlighted() == 2
        page.keyboard.press("ArrowUp")
        assert highlighted() == 1
        bg = options.nth(1).evaluate("e => getComputedStyle(e).backgroundColor")
        other = options.nth(0).evaluate("e => getComputedStyle(e).backgroundColor")
        assert bg != other, "the highlight is visible"
        assert active(page)["tag"] == "input", "focus stays in the field"
        title = options.nth(1).locator(".label").inner_text()
        page.keyboard.press("Enter")
        dlg.wait_for(state="hidden")
        page.wait_for_function("document.querySelector('[data-testid=shell]').dataset.route === 'lesson'")
        assert page.locator("[data-testid=header-title]").inner_text() == title

        # Reopening starts at the first result again, also without typing (review finding).
        page.keyboard.press("Control+k")
        dlg.wait_for(state="visible")
        page.keyboard.press("ArrowDown")
        page.keyboard.press("ArrowDown")
        assert highlighted() == 2
        page.keyboard.press("Escape")
        dlg.wait_for(state="hidden")
        page.keyboard.press("Control+k")
        dlg.wait_for(state="visible")
        assert highlighted() == 0, "a stale highlight survived reopening"

        # Typing resets the highlight to the first result; Enter with no match does nothing, and
        # the field points at no listbox that is not there.
        page.keyboard.press("ArrowDown")
        page.keyboard.type("zzzz")
        assert options.count() == 0
        assert field.get_attribute("aria-controls") is None
        page.keyboard.press("Enter")
        assert dlg.is_visible()
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_palette_groups_and_keys(launch, origin, browser_name):
    """Ctrl K lists groups in one order, Home and End reach the ends, and models, actions and
    settings open what they name."""
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="library/notes")
    page.wait_for_load_state("networkidle")  # the other screens are read ahead
    try:
        dlg = page.get_by_role("dialog", name="Search")
        field = dlg.get_by_role("combobox")
        options = dlg.get_by_role("option")
        groups = lambda: [g.get_attribute("aria-labelledby") and page.locator("#" + g.get_attribute("aria-labelledby")).inner_text() for g in dlg.get_by_role("group").all()]
        chosen = dlg.locator("[role=option][aria-selected=true]")

        def open_palette():
            page.keyboard.press("Control+k")
            dlg.wait_for(state="visible")

        open_palette()
        assert groups() == ["Recent topics", "Actions"], groups()
        page.keyboard.press("End")
        assert chosen.get_attribute("id") == options.last.get_attribute("id")
        page.keyboard.press("Home")
        assert chosen.get_attribute("id") == options.first.get_attribute("id")
        assert field.get_attribute("aria-activedescendant") == chosen.get_attribute("id")

        # Every group, in order.
        page.keyboard.type("s")
        order = ["Topics", "Notes", "Built-in models", "Actions", "Settings"]
        assert groups() == order, groups()

        # A built-in model, an action and a setting, each by keyboard alone.
        for words, route in (("parabola", None), ("plan", None), ("lesson mode", "settings/interface")):
            field.fill(words)
            if route is None:
                name, prefix = ("Built-in models", "lab/parabola") if words == "parabola" else ("Actions", "plan/")
                target = dlg.get_by_role("group", name=name).get_by_role("option").first
                for _ in range(options.count()):
                    if chosen.get_attribute("id") == target.get_attribute("id"):
                        break
                    page.keyboard.press("ArrowDown")
                page.keyboard.press("Enter")
                dlg.wait_for(state="hidden")
                page.wait_for_function("p => document.querySelector('[data-testid=shell]').dataset.route.startsWith(p)", arg=prefix)
            else:
                page.keyboard.press("Enter")
                dlg.wait_for(state="hidden")
                page.wait_for_function("r => document.querySelector('[data-testid=shell]').dataset.route === r", arg=route)
            assert page.evaluate("document.activeElement !== document.body"), f"focus lost after {words}"
            open_palette()
        page.keyboard.press("Escape")
        dlg.wait_for(state="hidden")
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_new_session_goes_to_start_with_an_empty_focused_field(launch, origin, browser_name):
    """The sidebar button and Alt N lead to the start screen (no dialog with a fixed list, D-68);
    Start is not a second nav item; from the start screen with text typed the field empties."""
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="plan/map")
    try:
        sidebar = page.locator("[data-testid=sidebar]")
        assert sidebar.get_by_role("button", name="Start", exact=True).count() == 0
        new = sidebar.get_by_role("button", name="New topic", exact=True)
        field = page.locator("[data-testid=start-input]")
        for how in ("button", "shortcut"):
            page.locator("[data-testid=sidebar]").get_by_role("button", name="Plan", exact=True).click()
            page.wait_for_function("document.querySelector('[data-testid=shell]').dataset.route.startsWith('plan')")
            if how == "button":
                new.click()
            else:
                # A click on a quiet spot: the middle of the plan is a map that takes clicks.
                page.locator("[data-testid=header]").click(position={"x": 500, "y": 20})
                page.keyboard.press("Alt+n")
            page.wait_for_selector("[data-testid=start]")
            wait_settled(page)
            assert page.get_by_role("dialog").count() == 0
            assert active(page)["testid"] == "start-input", f"{how}: {active(page)}"
            assert field.input_value() == ""
            assert new.get_attribute("aria-current") == "page"
            assert page.locator("[data-testid=start-topic]").count() == 2, "the topics of one subject are rows on the start screen"
        # Already on Start with text typed: New topic empties the field and keeps focus there.
        field.fill("Learn conversational Spanish")
        page.locator("[data-testid=start-topic]").first.focus()
        page.keyboard.press("Alt+n")
        wait_settled(page)
        assert field.input_value() == "" and active(page)["testid"] == "start-input"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_builtin_topics_open_and_fold(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="plan/map")
    try:
        sidebar = page.locator("[data-testid=sidebar]")
        unfold_builtin(page)
        sidebar.locator("[data-testid=builtin-topic][data-topic=ohm]").click()
        assert current_route(page) == "lesson"
        assert page.locator("h1[data-page-heading]").inner_text().strip() == "Ohm’s law"
        assert active(page)["heading"]
        # Folding a subject hides its topics, and the fold is kept.
        group = sidebar.get_by_role("button", name="Physics", exact=True)
        assert group.get_attribute("aria-expanded") == "true"
        group.click()
        assert group.get_attribute("aria-expanded") == "false"
        # A folded row stays in the page for the movement, out of reach and with no height.
        folded = """() => { const row = document.querySelector('[data-testid=sidebar] [data-topic=harmonic]');
          if (!row) return true;
          const fold = row.closest('[inert]');
          return !!fold && fold.getBoundingClientRect().height < 1; }"""
        page.wait_for_function(folded)
        goto(page, origin, "plan/map")
        page.wait_for_function(folded)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_own_topic_menu(launch, origin, browser_name):
    """Rename, pin and delete one of the learner's topics, by keyboard and by pointer."""
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="start")
    sidebar = page.locator("[data-testid=sidebar]")
    rows = sidebar.locator("[data-testid=topic-row]")
    menu = page.get_by_role("menu")

    def ask(text):
        page.keyboard.press("Alt+n")
        page.locator("[data-testid=start-input]").fill(text)
        page.keyboard.press("Enter")
        page.locator("[data-testid=own-topic]").wait_for()

    try:
        ask("First question")
        page.wait_for_timeout(30)
        ask("Second question")
        assert ["First" in t for t in rows.all_inner_texts()] == [False, True]

        # Pin by keyboard: the topic moves to the top; the menu stays inside the window.
        rows.nth(1).locator("[data-testid=topic-menu]").focus()
        page.keyboard.press("Enter")
        menu.wait_for()
        box = menu.bounding_box()
        assert box["x"] >= 0 and box["y"] >= 0 and box["y"] + box["height"] <= 900, box
        page.keyboard.press("Escape")
        assert menu.count() == 0 and active(page)["testid"] == "topic-menu", active(page)
        page.keyboard.press("Enter")
        menu.get_by_role("menuitem", name="Pin").click()
        page.wait_for_function("() => document.querySelector('[data-testid=topic-row]').innerText.includes('First')")

        # Rename.
        rows.first.hover()
        rows.first.locator("[data-testid=topic-menu]").click()
        menu.get_by_role("menuitem", name="Rename").click()
        name = page.get_by_role("dialog").get_by_role("textbox")
        assert name.input_value() == "First question"
        name.fill("Atoms")
        page.keyboard.press("Enter")
        page.get_by_role("dialog").wait_for(state="hidden")
        assert "Atoms" in rows.first.inner_text()

        # Delete asks first; Cancel keeps it. Deleting the open topic leads to Start.
        rows.nth(1).hover()
        for button in ("Cancel", "Delete"):
            rows.nth(1).locator("[data-testid=topic-menu]").click()
            menu.get_by_role("menuitem", name="Delete").click()
            dlg = page.get_by_role("dialog")
            assert "Second question" in dlg.inner_text()
            dlg.get_by_role("button", name=button, exact=True).click()
            dlg.wait_for(state="hidden")
            wait_settled(page)
            assert rows.count() == (2 if button == "Cancel" else 1)
        assert current_route(page) == "start"
        page.reload()
        page.wait_for_selector("[data-testid=start]")
        assert rows.count() == 1 and "Atoms" in rows.first.inner_text()
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_ready_lessons_go_into_a_folder(launch, origin, shots, browser_name):
    """A ready lesson that was opened is put into a folder by keyboard and by dragging: moved, never
    renamed or deleted, and still in the list of ready lessons (D-118)."""
    # Tall, so that the lesson and the folder are both in view: a list scrolled between the press
    # and the first move starts no drag.
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 2000), route="course/gradient-descent")
    side = page.locator("[data-testid=sidebar]")
    menu = page.get_by_role("menu")
    placed = lambda id: side.locator(f"[data-testid=topic-row][data-topic-id={id}]")
    try:
        # Its first answer gives the lesson a thread; before that there is nothing to place.
        unfold_builtin(page)
        lesson = side.locator("[data-testid=builtin-lesson][data-lesson=gradient-descent]")
        assert lesson.locator("[data-testid=builtin-menu]").count() == 0
        assert lesson.locator("[data-testid=lesson-open]").get_attribute("draggable") == "false"
        task = page.locator("[data-testid=course-task]").first
        task.locator("[data-testid=answer-input]").fill("2.3")
        task.get_by_test_id("course-check").click()
        lesson.locator("[data-testid=builtin-menu]").wait_for(state="attached")
        assert side.locator("[data-testid=topic-row]").count() == 0, "an unplaced lesson is not among my topics"

        side.get_by_role("button", name="New folder").click()
        page.locator("[data-testid=folder-name]").fill("Exam")
        page.get_by_role("radio", name="Physics", exact=True).check()
        page.locator("[data-testid=folder-save]").click()
        page.locator("[data-testid=folder-save]").wait_for(state="hidden")

        # By keyboard: the menu has the move alone, Escape gives the focus back.
        button = side.locator("[data-testid=builtin-topic][data-topic=sine] [data-testid=builtin-menu]")
        button.focus()
        page.keyboard.press("ArrowDown")
        menu.wait_for()
        assert [i.strip() for i in menu.get_by_role("menuitem").all_inner_texts()] == ["Move to…"]
        page.keyboard.press("Escape")
        assert menu.count() == 0 and active(page)["testid"] == "builtin-menu"
        page.keyboard.press("Enter")
        menu.get_by_role("menuitem", name="Move to…").press("Enter")
        menu.get_by_role("menuitem", name="Mathematics", exact=True).wait_for()
        menu.get_by_role("menuitem", name="Physics / Exam", exact=True).press("Enter")
        placed("t-sine").wait_for()
        page.wait_for_function("() => document.activeElement?.closest('[data-topic-id=t-sine]')")

        # By dragging it onto the folder.
        folder = side.get_by_role("group", name="Exam", exact=True)
        wait_settled(page)
        lesson.locator("[data-testid=lesson-open]").drag_to(folder)
        placed("t-gradient-descent").wait_for()
        placed("t-gradient-descent").locator("[data-testid=topic-menu]").click()
        assert [i.strip() for i in menu.get_by_role("menuitem").all_inner_texts()] == ["Move to…"]
        page.keyboard.press("Escape")

        # The page of the folder lists both, and the lesson opens as its page.
        folder.get_by_role("button", name="Exam", exact=True).click()
        topics = page.locator("[data-testid=place-topic]")
        names = sorted(t.strip() for t in topics.locator(".open").all_inner_texts())
        assert names == ["Gradient descent", "Sine and the unit circle"], names
        page.set_viewport_size({"width": 1440, "height": 900})
        wait_settled(page)
        shot(page, shots / f"place/{browser_name}-folder-1440.png", guard)
        topics.get_by_role("button", name="Gradient descent", exact=True).click()
        assert current_route(page) == "course/gradient-descent"
        assert placed("t-gradient-descent").locator("[data-testid=topic-open]").get_attribute("aria-current") == "page"

        # It lasts, and on a phone the menu needs no hover.
        page.reload()
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        assert placed("t-sine").count() == 1 and lesson.count() == 1
        page.set_viewport_size({"width": 393, "height": 852})
        page.locator("[data-testid=header-sidebar-toggle]").click()
        wait_settled(page)
        lesson.scroll_into_view_if_needed()
        assert float(lesson.locator(".action").evaluate("e => getComputedStyle(e).opacity")) == 1
        shot(page, shots / f"place/{browser_name}-sidebar-393.png", guard)
        folder.get_by_role("button", name="Exam", exact=True).click()
        wait_settled(page)
        assert horizontal_overflow(page) == []
        shot(page, shots / f"place/{browser_name}-folder-393.png", guard)

        # Without the folder the lessons stay under its subject.
        page.locator("[data-testid=folder-actions]").click()
        menu.get_by_role("menuitem", name="Delete").click()
        page.wait_for_function("() => document.querySelector('[data-testid=shell]').dataset.route === 'subject/physics'")
        assert page.locator("[data-testid=place-topic]").count() == 2
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name,viewport", per_browser("chromium", "webkit", viewports=((1440, 900), (393, 640), (640, 360))))
def test_footer_is_never_covered_by_topics(launch, origin, browser_name, viewport):
    """With many topics only the middle of the sidebar scrolls (D-105)."""
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=viewport, route="start")
    try:
        for i in range(14):
            page.locator("[data-testid=start-input]").fill(f"Question number {i} about something quite long to read")
            page.keyboard.press("Enter")
            page.locator("[data-testid=own-topic]").wait_for()
            page.keyboard.press("Alt+n")
            page.wait_for_selector("[data-testid=start]")
        if viewport[0] <= DRAWER_MAX:
            page.locator("[data-testid=header-sidebar-toggle]").click()
        wait_settled(page)
        for id in ("model-switcher", "nav-settings"):
            b = page.locator(f"[data-testid={id}]").bounding_box()
            assert b["y"] + b["height"] <= viewport[1], f"{id} below the window: {b}"
            hit = page.evaluate("([x, y, id]) => !!document.elementFromPoint(x, y)?.closest(`[data-testid=${id}]`)", [b["x"] + b["width"] / 2, b["y"] + b["height"] / 2, id])
            assert hit, f"{id} is covered"
        t = page.locator("[data-testid=sidebar-topics]")
        # A branch shows five topics and offers the rest; the built-in lessons start folded.
        t.get_by_role("button", name="9 more").click()
        unfold_builtin(page)
        wait_settled(page)
        assert t.evaluate("e => e.scrollHeight > e.clientHeight && e.clientHeight >= 60"), "the topics do not scroll"
        last = page.locator("[data-testid=builtin-topic]").last
        last.scroll_into_view_if_needed()
        b = last.bounding_box()
        assert b["y"] + b["height"] <= page.locator("[data-testid=model-switcher]").bounding_box()["y"]
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_model_switcher_in_the_web_demo(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="start")
    try:
        button = page.locator("[data-testid=model-switcher]")
        assert "Offline tutor" in button.inner_text()
        button.click()
        menu = page.get_by_role("dialog", name="Choose the model that answers")
        assert "desktop app" in menu.inner_text() and page.locator("[data-testid=model-manage]").count() == 0
        page.keyboard.press("Escape")
        assert menu.count() == 0 and active(page)["testid"] == "model-switcher"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- layout shift (B6)


@pytest.mark.parametrize("browser_name", per_browser("chromium", "firefox"))
def test_sidebar_toggle_has_no_jump(launch, origin, browser_name):
    """The page heading moves with the animation: never more than half of the total shift
    in one frame, and through several intermediate positions (I2). A step is measured against
    the time it took: a frame the busy machine lost is not a jump of the animation."""
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="plan/map")
    try:
        for direction in ("collapse", "expand"):
            xs, at = page.evaluate(
                """() => new Promise(resolve => {
                  const h = document.querySelector('h1[data-page-heading]');
                  const xs = [h.getBoundingClientRect().left], at = [performance.now()];
                  const toggle = [...document.querySelectorAll('[data-sidebar-toggle]')]
                    .find(e => e.getBoundingClientRect().width > 0 && !e.closest('[inert]'));
                  toggle.click();
                  const t0 = performance.now();
                  const tick = () => { xs.push(h.getBoundingClientRect().left); at.push(performance.now());
                    if (performance.now() - t0 < 700) requestAnimationFrame(tick); else resolve([xs, at]); };
                  requestAnimationFrame(tick);
                })"""
            )
            total = abs(xs[-1] - xs[0])
            assert total > 20, f"{direction}: heading did not move ({total}px); test is not measuring anything"
            frames = [max(1.0, (b - a) / 16.7) for a, b in zip(at, at[1:])]
            steps = [abs(b - a) / n for a, b, n in zip(xs, xs[1:], frames)]
            assert max(steps) <= total * 0.5, f"{direction}: jump of {max(steps):.0f}px of {total:.0f}px: {xs}"
            distinct = len({round(x) for x in xs})
            assert distinct >= 5, f"{direction}: only {distinct} positions, animation missing: {xs}"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- touch hit areas (E3)


@pytest.mark.parametrize("browser_name", per_browser("chromium", "webkit"))
def test_touch_hit_areas(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(393, 873), touch=True)
    try:
        assert page.evaluate("matchMedia('(pointer: coarse)').matches"), "touch emulation missing"
        for route in ROUTES:
            goto(page, origin, route)
            small = page.evaluate(
                """() => [...document.querySelectorAll(
                    'button, a[href], [role=tab], [role=switch], [role=radio], input, select, textarea, summary')]
                  .filter(e => { const r = e.getBoundingClientRect(); const s = getComputedStyle(e);
                    return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && !e.closest('[inert]')
                      && !e.closest('[data-hit-exempt]') && e.type !== 'range'
                      && (r.width < 43.5 || r.height < 43.5) })
                  .slice(0, 6).map(e => `${e.tagName.toLowerCase()} "${(e.innerText || e.getAttribute('aria-label') || '').trim().slice(0, 30)}" ${Math.round(e.getBoundingClientRect().width)}x${Math.round(e.getBoundingClientRect().height)}`)"""
            )
            assert not small, f"{route}: hit areas below 44 px: {small}"
            kbd = page.locator("kbd:visible").count()
            assert kbd == 0, f"{route}: keyboard hints shown on a touch screen"
        guard.check()
    finally:
        ctx.close()

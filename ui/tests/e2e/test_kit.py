"""Primitives (A5) on the internal UI kit page (`?route=kit`, not linked from navigation)."""

from __future__ import annotations

import pytest

from support import BROWSERS, active, horizontal_overflow, open_app, run_axe, wait_settled


def params(*browsers):
    return [pytest.param(b, id=b, marks=pytest.mark.xdist_group(b)) for b in browsers]


def kit(launch, origin, browser_name, viewport=(1440, 900), **kw):
    return open_app(launch(browser_name), origin, viewport=viewport, route="kit", **kw)


def focus_ring(page) -> bool:
    return page.evaluate(
        """() => { const e = document.activeElement; const s = getComputedStyle(e);
        return (s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) >= 2) || /0px 0px 0px [23]px/.test(s.boxShadow) }"""
    )


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_dialog_centred_trap_escape_return(launch, origin, browser_name):
    ctx, page, guard = kit(launch, origin, browser_name)
    try:
        opener = page.get_by_role("button", name="Open dialog")
        opener.click()
        dlg = page.get_by_role("dialog", name="Discard this attempt?")
        dlg.wait_for(state="visible")
        wait_settled(page)
        a = active(page)
        assert a["inDialog"] and a["text"] == "Keep working", f"initial focus: {a}"
        box = page.locator("[data-testid=dialog-panel]:visible").bounding_box()
        cx, cy = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
        assert abs(cx - 720) < 2 and abs(cy - 450) < 60, f"dialog not centred: {box}"
        for key in ["Tab"] * 6 + ["Shift+Tab"] * 6:
            page.keyboard.press(key)
            assert active(page)["inDialog"], f"focus escaped after {key}"
            assert not active(page)["tag"].startswith("h"), "dialog title received focus"
        page.keyboard.press("Escape")
        dlg.wait_for(state="hidden")
        assert active(page)["text"] == "Open dialog"
        # The confirm button closes with its result.
        opener.click()
        dlg.wait_for(state="visible")
        dlg.get_by_role("button", name="Discard").click()
        dlg.wait_for(state="hidden")
        assert page.locator("[data-testid=kit-result]").inner_text().strip() == "Discarded"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_dialog_decision_holds_during_exit(launch, origin, browser_name):
    """A second click while the dialog closes cannot change the decision the first one made:
    the panel is inert during the exit animation (plan review: double Apply, replace race)."""
    ctx, page, guard = kit(launch, origin, browser_name)
    try:
        page.get_by_role("button", name="Open dialog").click()
        dlg = page.get_by_role("dialog", name="Discard this attempt?")
        dlg.wait_for(state="visible")
        wait_settled(page)
        keep = dlg.get_by_role("button", name="Keep working").bounding_box()
        discard = dlg.get_by_role("button", name="Discard").bounding_box()
        centre = lambda b: (b["x"] + b["width"] / 2, b["y"] + b["height"] / 2)  # noqa: E731
        page.mouse.click(*centre(discard))
        page.mouse.click(*centre(keep))
        dlg.wait_for(state="hidden")
        assert page.locator("[data-testid=kit-result]").inner_text().strip() == "Discarded"
        # The next opening is interactive again.
        page.get_by_role("button", name="Open dialog").click()
        dlg.wait_for(state="visible")
        wait_settled(page)
        assert page.locator("[data-testid=dialog-panel]:visible").get_attribute("inert") is None
        dlg.get_by_role("button", name="Keep working").click()
        dlg.wait_for(state="hidden")
        assert page.locator("[data-testid=kit-result]").inner_text().strip() == "Kept"
        # By keyboard: focus stays in the dialog during the exit, then returns to the opener.
        opener = page.get_by_role("button", name="Open dialog")
        opener.focus()
        page.keyboard.press("Enter")
        dlg.wait_for(state="visible")
        wait_settled(page)
        dlg.get_by_role("button", name="Discard").focus()
        page.keyboard.press("Enter")
        during = page.evaluate("document.activeElement?.tagName")
        assert during == "DIALOG", f"focus left the closing dialog: {during}"
        dlg.wait_for(state="hidden")
        assert active(page)["text"] == "Open dialog"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_toast_waits_while_hovered_or_focused(launch, origin, browser_name):
    """The status toast (5 s) does not leave under the pointer or with focus inside (WCAG 2.2.1)."""
    ctx, page, guard = kit(launch, origin, browser_name)
    try:
        page.get_by_role("button", name="Show toast").click()
        toast = page.locator("[data-testid=toasts] [role=status] [data-testid=toast]")
        toast.wait_for(state="visible")
        toast.hover()
        page.wait_for_timeout(5600)
        assert toast.is_visible(), "the toast left under the pointer"
        page.mouse.move(5, 5)
        # Focus on its dismiss button holds it again before the rest time runs out.
        toast.get_by_role("button", name="Dismiss").focus()
        page.wait_for_timeout(5600)
        assert toast.is_visible(), "the toast left while focus was inside"
        page.get_by_role("button", name="Show toast").focus()
        # It resumes with the time it had left (almost all of its 5 s).
        toast.wait_for(state="detached", timeout=7000)

        # A new toast that appears under a resting pointer waits too (polish review).
        page.get_by_role("button", name="Show toast").click()
        toast.wait_for(state="visible")
        toast.hover()
        first = toast.get_attribute("data-id")
        page.get_by_role("button", name="Show toast").focus()
        page.keyboard.press("Enter")
        page.wait_for_function(f"document.querySelector('[role=status] [data-testid=toast]')?.dataset.id !== '{first}'")
        page.wait_for_timeout(5600)
        assert toast.is_visible(), "a new toast left under the resting pointer"
        page.mouse.move(5, 5)
        toast.wait_for(state="detached", timeout=7000)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("viewport", [(1440, 900), (393, 873)], ids=["desktop", "phone"])
def test_sheet_placement_and_focus(launch, origin, browser_name, viewport):
    ctx, page, guard = kit(launch, origin, browser_name, viewport=viewport)
    try:
        opener = page.get_by_role("button", name="Open sheet")
        opener.click()
        sheet = page.get_by_role("dialog", name="Skill details")
        sheet.wait_for(state="visible")
        wait_settled(page)
        box = page.locator("[data-testid=sheet-panel]:visible").bounding_box()
        w, h = viewport
        if w >= 800:
            assert abs(box["x"] + box["width"] - w) < 1 and abs(box["height"] - h) < 1, f"not a right sheet: {box}"
            assert box["width"] <= 480
        else:
            assert abs(box["y"] + box["height"] - h) < 1 and abs(box["width"] - w) < 1, f"not a bottom sheet: {box}"
        assert page.evaluate(
            "getComputedStyle(document.querySelector('[data-testid=sheet-scrim]')).backdropFilter"
        ) in ("none", ""), "scrim uses backdrop blur"
        assert active(page)["inDialog"]
        for _ in range(12):
            page.keyboard.press("Tab")
            assert active(page)["inDialog"]
        page.keyboard.press("Escape")
        sheet.wait_for(state="hidden")
        assert active(page)["text"] == "Open sheet"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("viewport", [(1440, 900), (360, 800)], ids=["desktop", "phone"])
def test_toast_live_region_and_placement(launch, origin, browser_name, viewport):
    ctx, page, guard = kit(launch, origin, browser_name, viewport=viewport)
    try:
        region = page.locator("[data-testid=toasts]")
        assert region.locator("[role=status]").count() == 1 and region.locator("[role=alert]").count() == 1
        page.get_by_role("button", name="Show toast").click()
        toast = region.locator("[data-testid=toast]")
        toast.wait_for(state="visible")
        assert "Saved" in region.locator("[role=status]").inner_text()
        wait_settled(page)
        t = toast.bounding_box()
        w, h = viewport
        assert t["y"] + t["height"] <= h - 8, "toast touches the bottom edge"
        if w >= 960:
            s = page.locator("[data-testid=sidebar]").bounding_box()
            assert t["x"] >= s["x"] + s["width"], f"toast covers the sidebar: {t} vs {s}"
            main = page.locator("#main").bounding_box()
            assert abs((t["x"] + t["width"] / 2) - (main["x"] + main["width"] / 2)) < 2, "toast not centred in main"
        hdr = page.locator("[data-testid=header]").bounding_box()
        assert t["y"] >= hdr["y"] + hdr["height"], "toast covers the header"
        page.get_by_role("button", name="Show alert toast").click()
        assert "Could not save" in region.locator("[role=alert]").inner_text()
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_switch_segmented_tooltip_table_focus(launch, origin, browser_name):
    ctx, page, guard = kit(launch, origin, browser_name)
    try:
        sw = page.get_by_role("switch", name="Graph grid")
        before = sw.get_attribute("aria-checked")
        sw.focus()
        page.keyboard.press("Space")
        assert sw.get_attribute("aria-checked") != before
        page.keyboard.press("Enter")
        assert sw.get_attribute("aria-checked") == before

        radios = page.get_by_role("radiogroup", name="Solid")
        radios.get_by_role("radio", name="Cylinder").click()
        page.keyboard.press("ArrowRight")
        cone = radios.get_by_role("radio", name="Cone")
        assert cone.get_attribute("aria-checked") == "true"
        assert active(page)["text"] == "Cone"
        assert radios.get_by_role("radio", name="Cylinder").get_attribute("tabindex") == "-1"

        pressed = page.get_by_role("group", name="Scale").get_by_role("button", name="Linear")
        assert pressed.get_attribute("aria-pressed") in ("true", "false")

        # Tooltip: after a delay, on keyboard focus and on hover; Escape hides it.
        page.keyboard.press("Escape")
        page.locator("body").click(position={"x": 1400, "y": 880})
        reset = page.get_by_role("button", name="Reset view")
        reset.focus()
        page.wait_for_timeout(150)
        assert page.locator("[role=tooltip]:visible").count() == 0, "tooltip appeared without delay"
        page.wait_for_timeout(500)
        tip = page.locator("[role=tooltip]:visible")
        assert tip.count() == 1 and tip.inner_text().strip() == "Reset view"
        page.keyboard.press("Escape")
        page.wait_for_timeout(250)
        assert page.locator("[role=tooltip]:visible").count() == 0

        table = page.locator("table")
        assert table.locator("caption").inner_text().strip() == "Height of the point"
        wrapper = page.locator("[data-testid=data-table]")
        assert wrapper.get_attribute("tabindex") == "0" and wrapper.get_attribute("role") == "region"
        assert table.locator("th[scope=col]").count() >= 2

        # Visible focus ring on the first focusable elements.
        page.locator("h1[data-page-heading]").focus()
        for _ in range(8):
            page.keyboard.press("Tab")
            assert focus_ring(page), f"no visible focus ring on {active(page)}"
        assert not horizontal_overflow(page)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.xdist_group("chromium")
@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("viewport", [(360, 800), (1440, 900)], ids=["360", "1440"])
def test_kit_axe(launch, origin, theme, viewport):
    ctx, page, guard = kit(launch, origin, "chromium", viewport=viewport, theme=theme, bypass_csp=True)
    try:
        assert run_axe(page) == []
        for opener, name in (("Open dialog", "Discard this attempt?"), ("Open sheet", "Skill details")):
            page.get_by_role("button", name=opener).click()
            page.get_by_role("dialog", name=name).wait_for(state="visible")
            wait_settled(page)
            v = run_axe(page)
            assert v == [], f"{name}: {v}"
            page.keyboard.press("Escape")
            page.get_by_role("dialog", name=name).wait_for(state="hidden")
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_row_is_one_target(launch, origin, browser_name):
    """D-54: the whole row is one button, including its tag and chevron."""
    ctx, page, guard = kit(launch, origin, browser_name)
    try:
        def click_at(locator):
            # A real pointer click at the element's centre: whatever sits on top receives it.
            b = locator.bounding_box()
            page.mouse.click(b["x"] + b["width"] / 2, b["y"] + b["height"] / 2)

        click_at(page.locator(".row", has_text="Shifting a parabola").get_by_text("Current", exact=True))
        assert page.locator("[data-testid=kit-result]").inner_text().strip() == "Shifting a parabola"
        click_at(page.locator(".row", has_text="Slope of a line").locator(".chevron"))
        assert page.locator("[data-testid=kit-result]").inner_text().strip() == "Slope of a line"
        guard.check()
    finally:
        ctx.close()

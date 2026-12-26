"""Skills (D5): five groups, D-54 rows with Preference / Active / Required tags and switches,
details in a sheet with sections, and a narrow layout that needs no sideways scrolling."""

from __future__ import annotations

import pytest

from support import BROWSERS, VIEWPORTS, active, goto, horizontal_overflow, open_app, run_axe, shot, wait_settled

GROUP_SIZES = {"0": 4, "1": 4, "2": 5, "3": 4, "4": 3}
SECTIONS = ["When to use", "Inputs", "Instructions", "Example", "Sample output", "Quality check", "Returns", "Untrusted data"]


def params(*browsers):
    return [pytest.param(b, id=b, marks=pytest.mark.xdist_group(b)) for b in browsers]


def skills(launch, origin, browser_name, route="skills/0", viewport=(1440, 900), **kw):
    touch = kw.pop("touch", viewport[0] < 800)
    return open_app(launch(browser_name), origin, viewport=viewport, route=route, touch=touch, **kw)


def focused_row(page) -> str:
    """Title of the Row whose cover button has focus ('' when focus is elsewhere)."""
    return page.evaluate(
        """() => { const e = document.activeElement; const id = e && e.getAttribute('aria-labelledby');
        const t = id && document.getElementById(id); return t ? t.textContent.trim() : '' }"""
    )


def rows(page):
    return page.locator("[data-testid=skill-list] .row")


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_rows_follow_d54_tags_and_switches(launch, origin, shots, browser_name):
    ctx, page, guard = skills(launch, origin, browser_name)
    try:
        for group, count in GROUP_SIZES.items():
            goto(page, origin, f"skills/{group}")
            assert rows(page).count() == count, f"group {group}"
            tags = [r.locator(".tag").inner_text() for r in rows(page).all()]
            switches = [r.get_by_role("switch").count() for r in rows(page).all()]
            if group == "2":
                assert set(tags) == {"Active"} and sum(switches) == 0, (tags, switches)
            elif group == "4":
                assert tags == ["Preference", "Required", "Preference"], tags
                assert switches == [1, 0, 1], switches
            else:
                assert set(tags) == {"Preference"} and all(s == 1 for s in switches), (tags, switches)
            # Each row has its own icon, so a list scans by shape (polish pass).
            icons = [r.locator(".tile svg").inner_html() for r in rows(page).all()]
            assert len(set(icons)) == count, f"group {group}: rows share an icon"
        # Every switch is named after its skill.
        goto(page, origin, "skills/0")
        assert page.get_by_role("switch", name="Use Placement check").is_checked()
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_switch_saves_and_row_stays_one_target(launch, origin, browser_name):
    ctx, page, guard = skills(launch, origin, browser_name)
    try:
        sw = page.get_by_role("switch", name="Use Curriculum planner")
        sw.click()
        assert sw.get_attribute("aria-checked") == "false"
        assert not page.get_by_role("dialog").is_visible(), "the switch must not open the details"
        page.wait_for_function(
            "() => JSON.stringify(JSON.parse(localStorage.getItem('atlas.store')).preferences.skills_off) === '[\"curriculum\"]'"
        )
        page.reload(wait_until="load")
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        goto(page, origin, "skills/0")
        assert page.get_by_role("switch", name="Use Curriculum planner").get_attribute("aria-checked") == "false"
        assert page.get_by_role("switch", name="Use Placement check").get_attribute("aria-checked") == "true"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("viewport", [(1440, 900), (393, 873)], ids=["desktop", "phone"])
def test_details_sheet_sections_placement_and_focus(launch, origin, shots, browser_name, viewport):
    ctx, page, guard = skills(launch, origin, browser_name, viewport=viewport)
    try:
        opener = page.locator("[data-testid=skill-list]").get_by_role("button", name="Placement check", exact=True)
        opener.click()
        sheet = page.get_by_role("dialog", name="Placement check")
        sheet.wait_for(state="visible")
        wait_settled(page)
        heads = sheet.locator("h3").all_inner_texts()
        assert heads == SECTIONS, heads
        assert sheet.locator("ol li").count() >= 3, "instructions are a numbered list"
        box = page.locator("[data-testid=sheet-panel]:visible").bounding_box()
        w, h = viewport
        if w >= 800:
            assert abs(box["x"] + box["width"] - w) < 1 and abs(box["height"] - h) < 1, box
        else:
            assert abs(box["y"] + box["height"] - h) < 1 and abs(box["width"] - w) < 1, box
        # One scroller only (no nested scrollers, M15).
        nested = page.evaluate(
            """() => [...document.querySelectorAll('[data-testid=sheet-panel] *')].filter(e => {
              const s = getComputedStyle(e); return /(auto|scroll)/.test(s.overflowY) && e.scrollHeight > e.clientHeight + 1 }).length"""
        )
        assert nested <= 1, f"{nested} scrolling regions in the sheet"
        shot(page, shots / f"skills/{browser_name}-{w}-sheet-preference.png", guard)
        # The switch inside the sheet drives the same preference as the row.
        sheet.get_by_role("switch", name="Use Placement check").click()
        page.keyboard.press("Escape")
        sheet.wait_for(state="hidden")
        assert page.get_by_role("switch", name="Use Placement check").get_attribute("aria-checked") == "false"
        assert focused_row(page) == "Placement check", f"focus must return to the row: {active(page)}"

        goto(page, origin, "skills/4")
        page.locator("[data-testid=skill-list]").get_by_role("button", name="Lesson review", exact=True).click()
        req = page.get_by_role("dialog", name="Lesson review")
        req.wait_for(state="visible")
        wait_settled(page)
        assert "cannot be turned off" in req.locator("[data-testid=skill-status]").inner_text()
        assert req.get_by_role("switch").count() == 0
        shot(page, shots / f"skills/{browser_name}-{w}-sheet-required.png", guard)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("width", [320, 360, 393, 559], ids=lambda w: f"{w}px")
def test_narrow_group_tabs_fit_without_scrolling(launch, origin, shots, browser_name, width):
    ctx, page, guard = skills(launch, origin, browser_name, viewport=(width, 700))
    try:
        tabs = page.get_by_role("tablist", name="Skill groups")
        assert page.locator("[data-testid=group-tabs]").count() == 1
        items = tabs.get_by_role("tab")
        assert items.count() == 5
        assert tabs.evaluate("e => e.scrollWidth <= e.clientWidth + 1"), "tab strip scrolls sideways"
        for b in items.all():
            box = b.bounding_box()
            assert box["x"] >= 0 and box["x"] + box["width"] <= width + 0.5, box
            if browser_name != "firefox":
                assert box["height"] >= 39.5, box
        assert page.locator("[data-testid=group-tabs] h2").inner_text() == "Curriculum · 4 skills"
        items.nth(2).click()
        assert page.locator("[data-testid=group-tabs] h2").inner_text() == "Visuals · 5 skills"
        assert rows(page).count() == 5
        # Roving focus with arrows, like the text tabs.
        items.nth(2).focus()
        page.keyboard.press("ArrowRight")
        assert active(page)["label"] == "Assessment"
        page.keyboard.press("End")
        assert active(page)["label"] == "Sources"
        assert page.locator("[data-testid=group-tabs] h2").inner_text() == "Sources · 3 skills"
        assert not horizontal_overflow(page)
        shot(page, shots / f"skills/{browser_name}-{width}-groups.png", guard)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params("chromium", "webkit"))
def test_wide_layout_keeps_text_tabs(launch, origin, browser_name):
    ctx, page, guard = skills(launch, origin, browser_name, viewport=(768, 1024))
    try:
        assert page.locator("[data-testid=group-tabs]").count() == 0
        names = page.get_by_role("tablist", name="Skill groups").get_by_role("tab").all_inner_texts()
        assert names == ["Curriculum", "Tutoring", "Visuals", "Assessment", "Sources"]
        page.get_by_role("tab", name="Assessment").click()
        assert rows(page).count() == 4
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("viewport", [(1440, 900), (393, 873)], ids=["desktop", "phone"])
def test_skills_screenshots(launch, origin, shots, theme, viewport):
    ctx, page, guard = skills(launch, origin, "chromium", viewport=viewport, theme=theme, reduced_motion="reduce")
    try:
        for group in ("0", "2", "4"):
            goto(page, origin, f"skills/{group}")
            wait_settled(page, 200)
            shot(page, shots / f"skills/{theme}-{viewport[0]}-group{group}.png", guard)
        goto(page, origin, "skills/3")
        page.locator("[data-testid=skill-list]").get_by_role("button", name="Exam builder", exact=True).click()
        page.get_by_role("dialog", name="Exam builder").wait_for(state="visible")
        wait_settled(page)
        shot(page, shots / f"skills/{theme}-{viewport[0]}-sheet.png", guard)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.xdist_group("chromium")
@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("viewport", [(360, 800), (1440, 900)], ids=["360", "1440"])
def test_skills_axe_with_open_sheet(launch, origin, theme, viewport):
    ctx, page, guard = skills(launch, origin, "chromium", viewport=viewport, theme=theme, bypass_csp=True)
    try:
        for group, name in (("0", "Placement check"), ("2", "Math plots"), ("4", "Lesson review")):
            goto(page, origin, f"skills/{group}")
            wait_settled(page, 200)
            assert run_axe(page) == [], f"group {group}"
            page.locator("[data-testid=skill-list]").get_by_role("button", name=name, exact=True).click()
            page.get_by_role("dialog", name=name).wait_for(state="visible")
            wait_settled(page)
            assert run_axe(page) == [], f"sheet {name}"
            page.keyboard.press("Escape")
            page.get_by_role("dialog", name=name).wait_for(state="hidden")
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("viewport", VIEWPORTS, ids=[f"{w}x{h}" for w, h in VIEWPORTS])
def test_skills_routes_fit_every_viewport(launch, origin, browser_name, viewport):
    ctx, page, guard = skills(launch, origin, browser_name, viewport=viewport)
    try:
        for group, count in GROUP_SIZES.items():
            goto(page, origin, f"skills/{group}")
            assert rows(page).count() == count
            assert not horizontal_overflow(page), f"skills/{group}: {horizontal_overflow(page)}"
            tablist = page.get_by_role("tablist", name="Skill groups")
            assert tablist.evaluate("e => e.scrollWidth <= e.clientWidth + 1"), "tabs scroll sideways"
        guard.check()
    finally:
        ctx.close()

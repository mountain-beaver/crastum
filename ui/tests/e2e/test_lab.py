"""Lab screen (D3, D22, E3, E4, E8): solids with segmented pressed state, result strip pinned to the
card (D-57), landscape layout, drag / touch / arrow rotation, no frames at rest, accessible data
table, and the strip of eight models with the seven topic models on their stages."""

from __future__ import annotations

import re

import pytest
from playwright.sync_api import expect

from support import (
    BROWSERS,
    VIEWPORTS,
    Guard,
    active,
    current_route,
    goto,
    horizontal_overflow,
    open_app,
    run_axe,
    shot,
    wait_settled,
)

VOLUME_CYLINDER = "169.65 cm³"
VOLUME_CONE = "56.55 cm³"


def params(*browsers):
    return [pytest.param(b, id=b, marks=pytest.mark.xdist_group(b)) for b in browsers]


def solids(launch, origin, browser_name, viewport=(1440, 900), **kw):
    kw.setdefault("reduced_motion", "reduce")
    return open_app(launch(browser_name), origin, viewport=viewport, route="lab/solids", **kw)


def box(page, selector):
    b = page.locator(selector).first.bounding_box()
    assert b, f"{selector} has no box"
    return b


def view(page):
    c = page.get_by_test_id("solid-canvas")
    return float(c.get_attribute("data-yaw")), float(c.get_attribute("data-pitch"))


def slider(page, name):
    return page.get_by_role("slider", name=name, exact=True)


# ---------------------------------------------------------------- segmented control, result strip


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_solid_toggle_has_pressed_state_and_updates_result(launch, origin, browser_name):
    ctx, page, guard = solids(launch, origin, browser_name)
    try:
        group = page.get_by_role("group", name="Solid")
        cylinder = group.get_by_role("button", name="Cylinder")
        cone = group.get_by_role("button", name="Cone")
        assert cylinder.get_attribute("aria-pressed") == "true"
        assert cone.get_attribute("aria-pressed") == "false"
        expect(page.get_by_test_id("result-volume")).to_have_text(VOLUME_CYLINDER)
        expect(page.get_by_test_id("result-area")).to_have_text("28.27 cm²")
        cone.click()
        assert cone.get_attribute("aria-pressed") == "true"
        assert cylinder.get_attribute("aria-pressed") == "false"
        expect(page.get_by_test_id("result-volume")).to_have_text(VOLUME_CONE)
        expect(page.get_by_test_id("result-area")).to_have_text("7.07 cm²")
        # Keyboard: Space presses the focused button.
        cylinder.focus()
        page.keyboard.press("Space")
        assert cylinder.get_attribute("aria-pressed") == "true"
        expect(page.get_by_test_id("result-volume")).to_have_text(VOLUME_CYLINDER)
        # The title does not repeat the selection (D19): the only heading is the page's h1 and h2s below.
        assert page.get_by_role("heading", name="Cylinder").count() == 0
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_sliders_drive_result_and_keep_focus(launch, origin, browser_name):
    ctx, page, guard = solids(launch, origin, browser_name)
    try:
        radius = slider(page, "Radius")
        radius.focus()
        page.keyboard.press("ArrowRight")  # step 0.5 cm
        assert radius.input_value() == "3.5"
        expect(page.get_by_test_id("result-volume")).to_have_text("230.91 cm³")
        assert active(page)["id"].endswith("radius"), "focus left the slider"
        slider(page, "Slice height").focus()
        page.keyboard.press("End")
        expect(page.get_by_test_id("result-area")).to_have_text("38.48 cm²")
        group = page.get_by_role("group", name="Solid")
        group.get_by_role("button", name="Cone").click()
        expect(page.get_by_test_id("result-area")).to_have_text("0 cm²")
        # Value text for assistive tech carries the unit.
        assert slider(page, "Radius").get_attribute("aria-valuetext") == "3.5 cm"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_result_status_stays_mounted_and_announces_full_result(launch, origin, browser_name):
    ctx, page, guard = solids(launch, origin, browser_name)
    try:
        status = page.get_by_test_id("result-status")
        assert status.get_attribute("role") == "status"
        assert status.inner_text() == "", "nothing may be announced on load"
        slider(page, "Height").focus()
        page.keyboard.press("ArrowRight")
        page.wait_for_function(
            "() => document.querySelector('[data-testid=result-status]').textContent.includes('Volume')", timeout=3000
        )
        text = status.inner_text()
        assert "Cylinder" in text and "Volume 183.78 cubic centimetres" in text and "Slice area 28.27" in text, text
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- layout at the seven viewports


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("viewport", VIEWPORTS, ids=lambda v: f"{v[0]}x{v[1]}")
def test_solids_layout_every_viewport(launch, origin, browser_name, viewport):
    touch = viewport[0] < 800
    ctx, page, guard = solids(launch, origin, browser_name, viewport=viewport, touch=touch)
    try:
        wait_settled(page)
        assert horizontal_overflow(page) == []
        card = box(page, "[data-testid=solids-card]")
        canvas = box(page, "[data-testid=solid-canvas]")
        strip = box(page, "[data-testid=result-strip]")
        assert canvas["width"] >= 150 and canvas["height"] >= 120, f"model too small: {canvas}"
        # D-57: the strip is the last element of the card, inside it, at its bottom edge.
        page.evaluate("document.querySelector('[data-testid=solids-card]').scrollIntoView({block: 'end'})")
        wait_settled(page, 150)
        card = box(page, "[data-testid=solids-card]")
        strip = box(page, "[data-testid=result-strip]")
        canvas = box(page, "[data-testid=solid-canvas]")
        assert abs((strip["y"] + strip["height"]) - (card["y"] + card["height"])) <= 1.5, f"strip not at card bottom: {strip} {card}"
        assert strip["y"] >= canvas["y"] + canvas["height"] - 1, "the strip must sit below the model"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("theme", ["dark", "light"])
def test_phone_portrait_model_controls_and_result_together(launch, origin, shots, browser_name, theme):
    """M3/D-57 at 393x873: model on top, sliders below, volume strip in view without scrolling."""
    ctx, page, guard = solids(launch, origin, browser_name, viewport=(393, 873), touch=True, theme=theme)
    try:
        wait_settled(page)
        canvas = box(page, "[data-testid=solid-canvas]")
        sliders = [box(page, f"[data-testid=field-{n}] input") for n in ("radius", "height", "slice")]
        strip = box(page, "[data-testid=result-strip]")
        assert canvas["y"] + canvas["height"] <= sliders[0]["y"] + 1, "model must be above the controls"
        for s in sliders:
            assert s["y"] + s["height"] <= 873 and s["height"] >= 44
            assert s["y"] + s["height"] <= strip["y"] + 1, "strip covers a slider"
        assert strip["y"] + strip["height"] <= 873
        # One-row sliders leave the model room to read (polish: the cylinder was 95 px wide).
        assert canvas["height"] >= 290, canvas
        # Readouts use the bundled mono font, never the platform fallback.
        page.wait_for_function(
            "() => [...document.fonts].some(f => f.family.replace(/[\"']/g, '') === 'JetBrains Mono' && f.status === 'loaded')"
        )
        family = page.locator("[data-testid=result-volume]").evaluate("e => getComputedStyle(e).fontFamily")
        assert family.replace('"', "").startswith("JetBrains Mono"), family
        # The prediction block is still reachable below.
        assert page.get_by_role("heading", name="Test your prediction").count() == 1
        guard.check()
        shot(page, shots / f"lab/{browser_name}-solids-393x873-{theme}.png", guard)
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("theme", ["dark", "light"])
def test_landscape_phone_model_left_controls_right(launch, origin, shots, browser_name, theme):
    """M4/E4/D3 at 640x360: model left, controls right, strip below, all within one screen."""
    ctx, page, guard = solids(launch, origin, browser_name, viewport=(640, 360), touch=True, theme=theme)
    try:
        wait_settled(page)
        header = box(page, "[data-testid=header]")
        assert round(header["height"]) == 40
        page.evaluate("document.querySelector('[data-testid=solids-card]').scrollIntoView({block: 'start'})")
        wait_settled(page, 150)
        canvas = box(page, "[data-testid=solid-canvas]")
        group = box(page, "[role=group][aria-label=Solid]")
        sliders = [box(page, f"[data-testid=field-{n}] input") for n in ("radius", "height", "slice")]
        strip = box(page, "[data-testid=result-strip]")
        for el in (group, *sliders):
            assert el["x"] >= canvas["x"] + canvas["width"] - 1, "controls must be right of the model"
        for el in (canvas, group, *sliders, strip):
            assert el["y"] >= -1 and el["y"] + el["height"] <= 360 + 1, f"not fully visible: {el}"
        assert canvas["width"] >= 250 and canvas["height"] >= 130
        guard.check()
        shot(page, shots / f"lab/{browser_name}-solids-640x360-{theme}.png", guard)
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("theme", ["dark", "light"])
def test_desktop_screenshots_and_prediction_in_reach(launch, origin, shots, browser_name, theme):
    ctx, page, guard = solids(launch, origin, browser_name, viewport=(1280, 720), theme=theme)
    try:
        wait_settled(page)
        canvas = box(page, "[data-testid=solid-canvas]")
        controls = box(page, "[data-testid=field-radius]")
        assert canvas["x"] + canvas["width"] <= controls["x"] + 1, "desktop: model left, controls right"
        # D21: the prediction heading starts within the first 720 px screen.
        heading = page.get_by_role("heading", name="Test your prediction").bounding_box()
        assert heading["y"] + heading["height"] < 720, f"prediction below the fold: {heading}"
        guard.check()
        shot(page, shots / f"lab/{browser_name}-solids-1280x720-{theme}.png", guard)
    finally:
        ctx.close()


# ---------------------------------------------------------------- rotation


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_mouse_drag_and_arrow_keys_rotate_without_changing_measurements(launch, origin, browser_name):
    ctx, page, guard = solids(launch, origin, browser_name)
    try:
        before = (page.get_by_test_id("result-volume").inner_text(), page.get_by_test_id("result-area").inner_text())
        yaw0, pitch0 = view(page)
        canvas = page.get_by_test_id("solid-canvas")
        b = canvas.bounding_box()
        cx, cy = b["x"] + b["width"] / 2, b["y"] + b["height"] / 2
        page.mouse.move(cx, cy)
        page.mouse.down()
        page.mouse.move(cx + 40, cy + 20, steps=4)
        page.mouse.move(cx + 80, cy + 30, steps=4)
        page.mouse.up()
        yaw1, pitch1 = view(page)
        assert yaw1 - yaw0 == pytest.approx(0.8, abs=0.12), (yaw0, yaw1)
        assert pitch1 - pitch0 == pytest.approx(0.3, abs=0.08), (pitch0, pitch1)
        # No more movement after release.
        page.mouse.move(cx - 60, cy)
        assert view(page) == (yaw1, pitch1)

        # Arrow keys (the canvas is focusable); a click focused it already.
        canvas.focus()
        page.keyboard.press("ArrowRight")
        page.keyboard.press("ArrowRight")
        page.keyboard.press("ArrowLeft")
        yaw2, _ = view(page)
        assert yaw2 - yaw1 == pytest.approx(0.13, abs=0.005)
        page.keyboard.press("ArrowUp")
        page.keyboard.press("ArrowDown")
        page.keyboard.press("ArrowDown")
        _, pitch2 = view(page)
        assert pitch2 - pitch1 == pytest.approx(-0.1, abs=0.005)
        for _ in range(40):
            page.keyboard.press("ArrowUp")
        assert view(page)[1] == pytest.approx(1.3, abs=0.001), "pitch must clamp"
        for _ in range(60):
            page.keyboard.press("ArrowDown")
        assert view(page)[1] == pytest.approx(0.04, abs=0.001), "pitch must clamp"
        assert active(page)["testid"] == "solid-canvas", "arrow keys moved focus"
        after = (page.get_by_test_id("result-volume").inner_text(), page.get_by_test_id("result-area").inner_text())
        assert after == before, "rotation changed a measurement"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_touch_pointer_drag_rotates_horizontally_only(launch, origin, browser_name):
    """A touch drag turns the model around the vertical axis; vertical finger movement is left to
    page scrolling (touch-action: pan-y), so pitch stays put."""
    ctx, page, guard = solids(launch, origin, browser_name, viewport=(393, 873), touch=True)
    try:
        canvas = page.get_by_test_id("solid-canvas")
        assert canvas.evaluate("e => getComputedStyle(e).touchAction") == "pan-y pinch-zoom"
        yaw0, pitch0 = view(page)
        b = canvas.bounding_box()
        x, y = b["x"] + b["width"] / 2, b["y"] + b["height"] / 2

        def ev(kind, dx, dy):
            canvas.dispatch_event(
                kind,
                {"pointerId": 7, "pointerType": "touch", "isPrimary": True, "clientX": x + dx, "clientY": y + dy,
                 "buttons": 0 if kind == "pointerup" else 1, "bubbles": True},
            )

        ev("pointerdown", 0, 0)
        ev("pointermove", 30, 10)
        ev("pointermove", 60, 25)
        ev("pointerup", 60, 25)
        yaw1, pitch1 = view(page)
        assert yaw1 - yaw0 == pytest.approx(0.6, abs=0.1)
        assert pitch1 == pitch0
        guard.check()
    finally:
        ctx.close()


def test_real_touch_swipe_rotates_and_vertical_swipe_scrolls(launch, origin):
    ctx, page, guard = solids(launch, origin, "chromium", viewport=(393, 873), touch=True)
    try:
        cdp = ctx.new_cdp_session(page)
        canvas = page.get_by_test_id("solid-canvas")
        b = canvas.bounding_box()
        x, y = b["x"] + b["width"] / 2, b["y"] + b["height"] / 2

        def swipe(dx, dy, steps=8):
            cdp.send("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": x, "y": y}]})
            for i in range(1, steps + 1):
                cdp.send("Input.dispatchTouchEvent", {"type": "touchMove", "touchPoints": [{"x": x + dx * i / steps, "y": y + dy * i / steps}]})
            cdp.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})

        yaw0, pitch0 = view(page)
        swipe(120, 0)
        yaw1, pitch1 = view(page)
        assert yaw1 - yaw0 > 0.6, (yaw0, yaw1)
        assert pitch1 == pitch0
        # A vertical swipe starting on the model scrolls the page and leaves the model alone.
        scroller = page.locator("#main")
        top0 = scroller.evaluate("e => e.scrollTop")
        swipe(0, -200)
        page.wait_for_timeout(400)
        assert view(page) == (yaw1, pitch1), "vertical scroll gesture rotated the model"
        assert scroller.evaluate("e => e.scrollTop") > top0, "the page did not scroll"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- no idle frames, DPR, redraw


COUNT_RAF = """
(() => {
  window.__raf = 0;
  const raf = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (cb) => { window.__raf++; return raf(cb); };
})();
"""


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_no_frames_at_rest(launch, origin, browser_name):
    ctx, page, guard = solids(launch, origin, browser_name, init_script=COUNT_RAF)
    try:
        wait_settled(page, 800)
        page.evaluate("window.__raf = 0")
        page.wait_for_timeout(1200)
        assert page.evaluate("window.__raf") == 0, "requestAnimationFrame at rest after load"
        # Input draws, then the scene rests again.
        page.get_by_test_id("solid-canvas").focus()
        page.keyboard.press("ArrowRight")
        page.wait_for_timeout(200)
        assert page.evaluate("window.__raf") >= 1, "input must redraw"
        page.wait_for_timeout(300)
        page.evaluate("window.__raf = 0")
        page.wait_for_timeout(1200)
        assert page.evaluate("window.__raf") == 0, "requestAnimationFrame at rest after input"
        guard.check()
    finally:
        ctx.close()


PIXELS = """
(token) => {
  const probe = document.createElement('i');
  probe.style.color = `var(${token})`;
  document.body.append(probe);
  const [r, g, b] = getComputedStyle(probe).color.match(/\\d+/g).map(Number);
  probe.remove();
  const c = document.querySelector('[data-testid=solid-canvas]');
  const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
  let opaque = 0, exact = 0;
  for (let i = 0; i < d.length; i += 4) {
    if (d[i + 3] > 0) opaque++;
    if (d[i + 3] === 255 && Math.abs(d[i] - r) < 10 && Math.abs(d[i + 1] - g) < 10 && Math.abs(d[i + 2] - b) < 10) exact++;
  }
  return { width: c.width, height: c.height, cssW: c.clientWidth, cssH: c.clientHeight, opaque, exact };
}
"""


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("theme", ["dark", "light"])
def test_canvas_is_crisp_at_dpr2_and_uses_token_colours(launch, origin, browser_name, theme):
    browser = launch(browser_name)
    ctx = browser.new_context(
        viewport={"width": 1280, "height": 720}, device_scale_factor=2, reduced_motion="reduce", color_scheme=theme
    )
    ctx.add_init_script(f"try{{localStorage.setItem('atlas.demo.theme','{theme}')}}catch(e){{}}")
    page = ctx.new_page()
    guard = Guard(origin)
    guard.attach(page)
    try:
        goto(page, origin, "lab/solids")
        wait_settled(page)
        px = page.evaluate(PIXELS, "--projection")
        assert px["width"] == round(px["cssW"] * 2) and px["height"] == round(px["cssH"] * 2), px
        assert px["opaque"] > 2000, "the model is not drawn"
        assert px["exact"] > 30, f"the slice is not drawn in the --projection token colour: {px}"
        # A size change resizes the backing store exactly once to the new device size and redraws.
        page.set_viewport_size({"width": 600, "height": 800})
        wait_settled(page)
        px2 = page.evaluate(PIXELS, "--projection")
        assert px2["width"] == round(px2["cssW"] * 2) and px2["width"] != px["width"], (px, px2)
        assert px2["exact"] > 30
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_system_theme_change_redraws_in_new_token_colours(launch, origin, browser_name):
    ctx, page, guard = solids(launch, origin, browser_name, theme="auto", color_scheme="dark")
    try:
        wait_settled(page)
        script = "(t) => { const c = document.querySelector('[data-testid=solid-canvas]'); const d = c.getContext('2d').getImageData(0,0,c.width,c.height).data; let sum = 0, n = 0; for (let i = 0; i < d.length; i += 4) if (d[i+3] > 200) { sum += d[i] + d[i+1] + d[i+2]; n++ } return n ? sum / n / 3 : -1 }"
        dark = page.evaluate(script, None)
        page.emulate_media(color_scheme="light")
        page.wait_for_timeout(300)
        light = page.evaluate(script, None)
        assert dark > 0 and light > 0 and abs(dark - light) > 20, (dark, light)
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- data table (sheet)


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_data_table_follows_state_and_returns_focus(launch, origin, browser_name):
    ctx, page, guard = solids(launch, origin, browser_name)
    try:
        opener = page.get_by_role("button", name="Open data table")
        opener.click()
        sheet = page.get_by_role("dialog", name="Data table")
        sheet.wait_for(state="visible")
        wait_settled(page)
        table = sheet.get_by_role("table")
        assert "Cylinder · radius 3 cm · height 6 cm · volume 169.65 cm³" in table.locator("caption").inner_text()
        heads = [h.strip() for h in table.locator("thead th").all_inner_texts()]
        assert heads == ["Slice %", "Height cm", "Radius cm", "Area cm²"]
        wrap = sheet.get_by_test_id("data-table")
        assert wrap.evaluate("e => e.scrollWidth <= e.clientWidth"), "the table must fit the sheet at this width"
        assert table.locator("thead th[scope=col]").count() == 4 and table.locator("tbody th[scope=row]").count() == 5
        current = table.locator("tbody tr[aria-current=true]")
        assert current.count() == 1
        cells = [c.strip() for c in current.locator("th, td").all_inner_texts()]
        assert cells == ["50 · current", "3", "3", "28.27"], cells
        page.keyboard.press("Escape")
        sheet.wait_for(state="hidden")
        assert active(page)["label"] == "Open data table", active(page)

        # Cone at 55 %: the table gets a sixth row and the cone radius.
        page.get_by_role("group", name="Solid").get_by_role("button", name="Cone").click()
        slider(page, "Slice height").focus()
        page.keyboard.press("ArrowRight")
        opener.click()
        sheet.wait_for(state="visible")
        wait_settled(page)
        assert table.locator("tbody tr").count() == 6
        cells = [c.strip() for c in table.locator("tbody tr[aria-current=true]").locator("th, td").all_inner_texts()]
        assert cells == ["55 · current", "3.3", "1.35", "5.73"], cells
        assert table.locator("tbody tr").first.locator("td").all_inner_texts() == ["0", "3", "28.27"]
        assert table.locator("tbody tr").last.locator("td").all_inner_texts() == ["6", "0", "0"]
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_data_table_sheet_is_a_bottom_sheet_on_phones(launch, origin, browser_name):
    ctx, page, guard = solids(launch, origin, browser_name, viewport=(393, 873), touch=True)
    try:
        page.get_by_role("button", name="Open data table").click()
        page.get_by_role("dialog", name="Data table").wait_for(state="visible")
        wait_settled(page)
        panel = page.locator("[data-testid=sheet-panel]:visible").bounding_box()
        assert abs(panel["y"] + panel["height"] - 873) < 1 and abs(panel["width"] - 393) < 1
        assert page.get_by_test_id("data-table").evaluate("e => e.scrollWidth <= e.clientWidth"), "table clipped on a phone"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("viewport", [(360, 800), (1440, 900)], ids=["360", "1440"])
def test_axe_solids_with_open_table_and_answered_prediction(launch, origin, browser_name, theme, viewport):
    ctx, page, guard = solids(launch, origin, browser_name, viewport=viewport, theme=theme, touch=viewport[0] < 800, bypass_csp=True)
    try:
        page.get_by_role("button", name="It halves").click()
        wait_settled(page)
        assert run_axe(page) == []
        page.get_by_role("button", name="Open data table").click()
        page.get_by_role("dialog", name="Data table").wait_for(state="visible")
        wait_settled(page)
        assert run_axe(page) == []
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- reset, keyboard order, prediction


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_reset_restores_everything_and_keeps_focus(launch, origin, browser_name):
    ctx, page, guard = solids(launch, origin, browser_name)
    try:
        page.get_by_role("group", name="Solid").get_by_role("button", name="Cone").click()
        slider(page, "Radius").focus()
        page.keyboard.press("ArrowRight")
        page.get_by_test_id("solid-canvas").focus()
        page.keyboard.press("ArrowRight")
        reset = page.get_by_role("button", name="Reset")
        reset.focus()
        reset.press("Enter")
        assert active(page)["text"] == "Reset", "focus must stay on Reset (E8)"
        assert page.get_by_role("group", name="Solid").get_by_role("button", name="Cylinder").get_attribute("aria-pressed") == "true"
        assert slider(page, "Radius").input_value() == "3"
        expect(page.get_by_test_id("result-volume")).to_have_text(VOLUME_CYLINDER)
        assert view(page) == (0.4, 0.36)
        page.wait_for_function(
            "() => document.querySelector('[data-testid=result-status]').textContent.startsWith('Model reset')", timeout=3000
        )
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_keyboard_reaches_every_control_in_order(launch, origin, browser_name):
    ctx, page, guard = solids(launch, origin, browser_name)
    try:
        page.get_by_test_id("solid-canvas").focus()
        names = []
        for _ in range(7):
            page.keyboard.press("Tab")
            names.append(
                page.evaluate(
                    "() => { const e = document.activeElement; return (e.labels && e.labels[0] ? e.labels[0].innerText : (e.getAttribute('aria-label') || e.innerText)).trim() }"
                )
            )
        assert names == ["Cylinder", "Cone", "Reset", "Radius", "Height", "Slice height", "Open data table"], names
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_prediction_feedback_keeps_focus_and_follows_sliders(launch, origin, browser_name):
    ctx, page, guard = solids(launch, origin, browser_name)
    try:
        feedback = page.get_by_test_id("prediction-feedback")
        assert feedback.get_attribute("role") == "status" and feedback.inner_text() == ""
        wrong = page.get_by_role("button", name="It halves")
        wrong.focus()
        wrong.press("Enter")
        # The core grades the choice (stage 04): wait for its receipt.
        expect(wrong).to_contain_text("incorrect")
        expect(feedback).to_have_text(re.compile(r"^Not quite\."))
        assert active(page)["text"].startswith("It halves"), "focus must stay on the chosen answer"
        right = page.get_by_role("button", name="It falls to one third")
        right.click()
        expect(feedback).to_have_text(re.compile(r"^Correct\."))
        text = feedback.inner_text()
        assert text.startswith("Correct.") and "cylinder holds 169.65 cm³" in text and "cone holds 56.55 cm³" in text, text
        assert "correct" in right.inner_text() and "incorrect" not in wrong.inner_text()
        slider(page, "Height").focus()
        page.keyboard.press("ArrowRight")
        assert feedback.inner_text() == "The numbers changed. Choose an answer again to compare."
        assert "incorrect" not in right.inner_text() and "correct" not in right.inner_text().replace("incorrect", "")
        # Moving the slider back does not revive the old answer.
        page.keyboard.press("ArrowLeft")
        assert feedback.inner_text() == "The numbers changed. Choose an answer again to compare."
        assert "correct" not in right.inner_text()
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_touch_targets_on_phone(launch, origin, browser_name):
    ctx, page, guard = solids(launch, origin, browser_name, viewport=(393, 873), touch=True)
    try:
        small = page.evaluate(
            """() => [...document.querySelectorAll('[data-testid=solids-card] button, [data-testid=solids-card] input, .choices button')]
              .map(e => [e.getAttribute('aria-label') || e.innerText || e.id, e.getBoundingClientRect().height])
              .filter(([, h]) => h < 43.5)"""
        )
        assert small == [], f"hit areas below 44 px: {small}"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- the strip of models

MODELS = ["Sine", "Parabola", "Slope", "Oscillation", "Ohm’s law", "Binary search", "Powers of two", "3D solids"]
# (route tab, title of the lesson that "Open topic" opens)
TOPICS = [
    ("sine", "Sine and the unit circle"),
    ("parabola", "Shifting a parabola"),
    ("slope", "Slope of a line"),
    ("harmonic", "Harmonic motion"),
    ("ohm", "Ohm’s law"),
    ("binary-search", "Binary search"),
    ("powers-of-two", "Powers of two"),
]


def model(launch, origin, browser_name, tab, viewport=(1440, 900), **kw):
    kw.setdefault("reduced_motion", "reduce")
    return open_app(launch(browser_name), origin, viewport=viewport, route=f"lab/{tab}", **kw)


def tab_named(page, name):
    return page.get_by_role("tab", name=name, exact=True)


def in_strip(page, name):
    """The tab lies wholly inside the visible part of the strip."""
    strip = page.get_by_role("tablist", name="Models").bounding_box()
    tab = tab_named(page, name).bounding_box()
    return tab["x"] >= strip["x"] - 1 and tab["x"] + tab["width"] <= strip["x"] + strip["width"] + 1


def scroll_of_strip(page):
    return page.get_by_role("tablist", name="Models").evaluate("e => [e.scrollWidth, e.clientWidth]")


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("viewport", [(1440, 900), (393, 873), (320, 640), (640, 360)], ids=lambda v: f"{v[0]}x{v[1]}")
def test_strip_shows_eight_models_and_never_scrolls_the_page(launch, origin, shots, browser_name, viewport):
    ctx, page, guard = model(launch, origin, browser_name, "sine", viewport=viewport, touch=viewport[0] < 800)
    try:
        wait_settled(page)
        tabs = page.get_by_role("tablist", name="Models").get_by_role("tab")
        assert [t.strip().replace("\n", " ") for t in tabs.all_inner_texts()] == MODELS
        icons = tabs.evaluate_all("els => els.map(e => e.querySelector('svg').innerHTML)")
        assert len(set(icons)) == 8, "every model has its own icon"
        tops = tabs.evaluate_all("els => els.map(e => Math.round(e.getBoundingClientRect().top))")
        assert len(set(tops)) == 1, f"one row: {tops}"
        assert horizontal_overflow(page) == []
        width, seen = scroll_of_strip(page)
        more = page.get_by_test_id("strip-more-end")
        if viewport[0] == 1440:
            assert width <= seen + 1, "all eight fit a wide screen"
            assert more.count() == 0
        else:
            assert width > seen, "the strip scrolls inside itself"
            expect(more).to_be_visible()
            # Paging with the cue keeps the focus where it was, also when the cue goes away.
            tab_named(page, "Sine").focus()
            for _ in range(8):
                if more.count() == 0:
                    break
                more.click()
                wait_settled(page, 100)
            expect(more).to_have_count(0)
            assert active(page)["role"] == "tab", active(page)
            assert current_route(page) == "lab/sine", "paging does not choose a model"
            tab_named(page, "3D solids").click()
            page.wait_for_function("() => { const l = document.querySelector('[role=tablist]'); return l.scrollLeft + l.clientWidth >= l.scrollWidth - 1 }")
            assert in_strip(page, "3D solids")
            expect(page.get_by_test_id("strip-more-start")).to_be_visible()
            expect(more).to_have_count(0)
            assert horizontal_overflow(page) == []
        guard.check()
        shot(page, shots / f"lab/{browser_name}-strip-{viewport[0]}x{viewport[1]}.png", guard)
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_strip_keyboard_moves_focus_selection_and_scroll(launch, origin, browser_name):
    ctx, page, guard = model(launch, origin, browser_name, "sine", viewport=(393, 873))
    try:
        tab_named(page, "Sine").focus()
        for key, name, tab in (
            ("ArrowRight", "Parabola", "parabola"),
            ("End", "3D solids", "solids"),
            ("ArrowRight", "Sine", "sine"),
            ("ArrowLeft", "3D solids", "solids"),
            ("Home", "Sine", "sine"),
        ):
            page.keyboard.press(key)
            assert current_route(page) == f"lab/{tab}", key
            a = active(page)
            assert a["role"] == "tab" and a["text"].replace("\n", " ") == name, (key, a)
            assert tab_named(page, name).get_attribute("aria-selected") == "true"
            assert page.locator("[role=tab][tabindex='0']").count() == 1
            wait_settled(page, 150)
            assert in_strip(page, name), f"{name} is not in view after {key}"
        # Tab leaves the strip for the model.
        page.keyboard.press("Tab")
        assert active(page)["role"] != "tab"
        panel = page.get_by_role("tabpanel")
        assert panel.get_attribute("aria-labelledby") == "lab-tab-sine"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_models_switch_on_the_strip_and_the_choice_is_remembered(launch, origin, browser_name):
    ctx, page, guard = solids(launch, origin, browser_name)
    try:
        tab = tab_named(page, "Parabola")
        tab.click()
        assert tab.get_attribute("aria-selected") == "true"
        assert page.get_by_test_id("lab-model").get_attribute("data-model") == "parabola"
        assert page.get_by_test_id("solid-canvas").count() == 0
        assert active(page)["role"] == "tab", "focus must stay on the tab"
        nav = page.locator("[data-testid=sidebar]")
        nav.get_by_role("button", name="Plan", exact=True).click()
        nav.get_by_role("button", name="Lab", exact=True).click()
        assert current_route(page) == "lab/parabola"
        tab_named(page, "3D solids").click()
        assert page.get_by_test_id("solid-canvas").count() == 1
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- the topic models


INKED = """e => { const d = e.getContext('2d').getImageData(0, 0, e.width, e.height).data;
  let n = 0; for (let i = 3; i < d.length; i += 4) if (d[i] > 0) n++; return n }"""


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("tab,lesson", TOPICS, ids=[t for t, _ in TOPICS])
def test_topic_model_draws_follows_its_slider_and_opens_its_topic(launch, origin, shots, browser_name, tab, lesson):
    ctx, page, guard = model(launch, origin, browser_name, tab)
    try:
        wait_settled(page)
        canvas = page.get_by_test_id("scene-canvas")
        control = page.get_by_test_id("scene-slider")
        readout = page.get_by_test_id("scene-readout")
        assert page.get_by_role("tabpanel").get_by_role("heading", level=2).count() == 1, "one title line"
        if tab == "sine":
            picture = lambda: canvas.get_attribute("aria-label")
            assert canvas.locator("path").count() > 10, "the wheel is not drawn"
        else:
            picture = lambda: canvas.evaluate("e => e.toDataURL()")
            assert canvas.evaluate(INKED) > 1000, "the scene is not drawn"
        assert canvas.bounding_box()["height"] >= 300, "the model is the centre of the screen"
        before = (readout.inner_text(), picture())
        control.focus()
        page.keyboard.press("ArrowRight")
        moved = control.input_value()
        wait_settled(page, 150)
        assert readout.inner_text() != before[0] and picture() != before[1], "the slider changed nothing"
        assert active(page)["testid"] == "scene-slider"
        # The model stays where it was left while another one is open.
        tab_named(page, "3D solids").click()
        page.get_by_role("tab").nth([t for t, _ in TOPICS].index(tab)).click()
        assert control.input_value() == moved
        # The data table follows.
        page.get_by_test_id("scene-table-toggle").click()
        expect(page.get_by_role("table")).to_be_visible()
        assert horizontal_overflow(page) == []
        guard.check()
        shot(page, shots / f"lab/{browser_name}-{tab}-1440x900.png", guard)
        page.get_by_test_id("lab-open-topic").click()
        page.wait_for_function("() => document.querySelector('[data-testid=shell]').dataset.route === 'lesson'")
        assert page.get_by_role("heading", level=1).inner_text() == lesson
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
@pytest.mark.parametrize("viewport", [(393, 873), (320, 640), (640, 360)], ids=lambda v: f"{v[0]}x{v[1]}")
@pytest.mark.parametrize("tab", ["sine", "harmonic", "ohm"])
def test_topic_model_fits_a_phone(launch, origin, shots, browser_name, viewport, tab):
    ctx, page, guard = model(launch, origin, browser_name, tab, viewport=viewport, touch=True)
    try:
        wait_settled(page)
        assert horizontal_overflow(page) == []
        small = page.evaluate(
            """() => [...document.querySelectorAll('[role=tabpanel] button, [role=tabpanel] input, [role=tab]')]
              .map(e => [e.getAttribute('aria-label') || e.innerText, e.getBoundingClientRect().height])
              .filter(([, h]) => h < 43.5)"""
        )
        assert small == [], f"hit areas below 44 px: {small}"
        # With the model scrolled to the top, picture and slider share the screen.
        page.evaluate("document.querySelector('[data-testid=lab-model]').scrollIntoView({block: 'start'})")
        wait_settled(page, 150)
        picture = box(page, "[data-testid=scene-canvas]")
        control = box(page, "[data-testid=scene-slider]")
        assert picture["y"] >= 0 and control["y"] + control["height"] <= viewport[1] + 1, (picture, control)
        guard.check()
        shot(page, shots / f"lab/{browser_name}-{tab}-{viewport[0]}x{viewport[1]}.png", guard)
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_wheel_full_screen_covers_the_window_and_asking_opens_the_topic(launch, origin, browser_name):
    """The settle of a new model must leave no transform behind, or "full screen" stays in the card."""
    ctx, page, guard = model(launch, origin, browser_name, "parabola", reduced_motion="no-preference")
    try:
        tab_named(page, "Sine").click()
        wait_settled(page)
        expand = page.get_by_role("button", name="Expand lab")
        expand.click()
        wheel = page.get_by_role("dialog")
        wait_settled(page)
        b = wheel.bounding_box()
        assert (b["x"], b["y"], b["width"], b["height"]) == (0, 0, 1440, 900), b
        page.keyboard.press("Escape")
        expect(wheel).to_have_count(0)
        assert active(page)["label"] == "Expand lab", active(page)
        # Settings come above everything: the expanded lab gives way.
        expand.click()
        page.keyboard.press("Control+,")
        page.get_by_test_id("settings-window").wait_for()
        assert page.evaluate("() => !!document.elementFromPoint(720, 450).closest('[data-testid=settings-window]')")
        page.keyboard.press("Escape")
        page.get_by_test_id("settings-window").wait_for(state="detached")
        expand.click()
        # No conversation here, so the wheel's own button says what it does.
        page.get_by_role("dialog").get_by_role("button", name="Open topic").click()
        page.wait_for_function("() => document.querySelector('[data-testid=shell]').dataset.route === 'lesson'")
        assert page.get_by_role("heading", level=1).inner_text() == "Sine and the unit circle"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_settings_survive_a_visit_to_another_model_but_not_reset(launch, origin, browser_name):
    ctx, page, guard = solids(launch, origin, browser_name)
    try:
        page.get_by_role("group", name="Solid").get_by_role("button", name="Cone").click()
        slider(page, "Radius").focus()
        page.keyboard.press("ArrowRight")
        page.get_by_test_id("solid-canvas").focus()
        page.keyboard.press("ArrowRight")
        yaw = view(page)
        page.get_by_role("button", name="It halves").click()
        tab_named(page, "Parabola").click()
        tab_named(page, "3D solids").click()
        assert page.get_by_role("group", name="Solid").get_by_role("button", name="Cone").get_attribute("aria-pressed") == "true"
        assert slider(page, "Radius").input_value() == "3.5"
        assert view(page) == yaw
        expect(page.get_by_test_id("prediction-feedback")).to_have_text(re.compile(r"^Not quite\."))
        # Reset forgets the answer for good: it must not come back when the numbers match again.
        page.get_by_role("button", name="Reset").click()
        assert page.get_by_test_id("prediction-feedback").inner_text() == ""
        slider(page, "Height").focus()
        page.keyboard.press("ArrowRight")
        page.keyboard.press("ArrowLeft")
        assert page.get_by_test_id("prediction-feedback").inner_text() == ""
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_modified_arrow_keys_are_left_to_the_browser(launch, origin, browser_name):
    ctx, page, guard = solids(launch, origin, browser_name)
    try:
        canvas = page.get_by_test_id("solid-canvas")
        canvas.focus()
        before = view(page)
        handled = canvas.evaluate(
            """el => { const e = new KeyboardEvent('keydown', { key: 'ArrowLeft', altKey: true, bubbles: true, cancelable: true });
              el.dispatchEvent(e); return e.defaultPrevented }"""
        )
        assert handled is False and view(page) == before
        summary = canvas.evaluate("e => document.getElementById(e.getAttribute('aria-describedby').split(' ')[1]).textContent")
        assert summary == "Radius 3 cm, height 6 cm, slice at 50 percent of the height with radius 3 cm."
        guard.check()
    finally:
        ctx.close()

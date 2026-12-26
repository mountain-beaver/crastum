"""Stage 06 accessibility pass (reference/TESTING.md, "Accessibility"), through the public UI of
the release web bundle in Chromium, Firefox and WebKit:

- a keyboard-only walk through every route: each stop has a name, shows a visible focus
  ring, nothing is a trap, and every visible control is reachable with Tab;
- modal layers (search, notes, skill sheet, plan sheet, table sheet, confirmation): focus
  stays inside while open, Escape closes, focus returns to the opener;
- 200 % zoom without horizontal scrolling and without losing a control: the layout of 200 %
  on 1280x720 (a 640x360 CSS viewport at devicePixelRatio 2) and 200 % text size;
- reduced motion: no infinite animation and near-zero transitions on every route;
- semantic tables: caption or label, column and row headers, no layout tables;
- landmarks and one level-one heading per route.

Emulation notes (recorded in out/e2e.txt): the zoom is the layout of 200 %, not the browser
zoom control; the screen reader is represented by the accessibility tree (roles, names,
live regions as the browser exposes them), not by NVDA, Orca or VoiceOver.
"""

from __future__ import annotations

import pytest
from answers import enter, open_lesson, pack, per_browser, right_value
from conftest import open_page
from playwright.sync_api import expect
from support import BROWSERS, ROUTES, active, horizontal_overflow, open_weekly, run_axe, wait_settled

ENGINES = per_browser(*BROWSERS)

# The routes walked with the keyboard: one per area (the tabs of an area share most controls).
WALK_ROUTES = [
    "lesson",
    "start",
    "plan/map",
    "plan/route",
    "plan/confidence",
    "practice/review",
    "practice/training",
    "lab/solids",
    "lab/sine",
    "lab/parabola",
    "library/sources",
    "skills/0",
    "settings/interface",
    "settings/models",
    "settings/data",
    "settings/privacy",
    "settings/advanced",
]

# Firefox also stops at every box that scrolls, and such a box has no number from MARK_VISIBLE: the
# probe numbers it itself, or two of them in one page would look like one stop met twice.
FOCUS_PROBE = """() => {
  const e = document.activeElement;
  if (!e || e === document.body || e === document.documentElement) return null;
  e.dataset.walkId ??= 'box-' + (window.__walkBoxes = (window.__walkBoxes ?? 0) + 1);
  const r = e.getBoundingClientRect(), s = getComputedStyle(e);
  const name = (e.getAttribute('aria-label') || e.getAttribute('aria-labelledby') && [...e.getAttribute('aria-labelledby').split(' ')]
      .map(i => document.getElementById(i)?.textContent || '').join(' ') || e.innerText || e.value || e.getAttribute('title') || '').trim();
  // The ring may sit on the field's frame (a text area inside its composer), up to three levels out.
  const shows = (n) => { const c = getComputedStyle(n); return (c.outlineStyle !== 'none' && parseFloat(c.outlineWidth) >= 2) || (c.boxShadow && c.boxShadow !== 'none'); };
  let ring = shows(e);
  for (let n = e.parentElement, i = 0; !ring && n && i < 3; n = n.parentElement, i++) ring = shows(n);
  const el = e.tagName.toLowerCase();
  return { el, id: e.id, testid: e.dataset.testid || '', role: e.getAttribute('role') || '', name,
    ring: !!ring, outline: s.outlineStyle + ' ' + s.outlineWidth + ' ' + s.outlineColor, shadow: s.boxShadow,
    w: r.width, h: r.height, inView: r.right > 0 && r.bottom > 0 && r.left < innerWidth && r.top < innerHeight,
    key: e.dataset.walkId, mark: e.dataset.focusMark ?? '', label: e.dataset.testid || (el + ':' + name.slice(0, 40)),
    modal: !!e.closest('dialog[open]') };
}"""

FOCUSABLE_SELECTOR = (
    'a[href], button:not([disabled]), input:not([disabled]):not([type=hidden]), select:not([disabled]), '
    'textarea:not([disabled]), [tabindex]:not([tabindex="-1"]), summary, [role=tab], [role=radio], [role=slider]'
)

# Numbers every control in document order, and lists the visible ones that are in the Tab order
# (tabindex not -1) with their id: the walk must reach each of them. Controls of a roving group
# (a tab list, a radio group) have one stop for the group: they carry tabindex -1 and are not listed.
MARK_VISIBLE = """(sel) => {
  const out = [];
  document.querySelectorAll(sel).forEach((e, i) => {
    e.dataset.walkId = String(i);
    if (e.closest('[inert]') || e.closest('[hidden]') || e.closest('dialog:not([open])')) return;
    if (e.closest('details:not([open]) > :not(summary)')) return;
    const r = e.getBoundingClientRect(), s = getComputedStyle(e);
    if (r.width === 0 || r.height === 0 || s.visibility === 'hidden' || s.display === 'none') return;
    if (e.closest('[data-testid=sidebar][data-state=closed]')) return;
    if (e.getAttribute('tabindex') === '-1') return;
    out.push([String(i), e.dataset.testid || (e.tagName.toLowerCase() + ':' + ((e.getAttribute('aria-label') || e.innerText || e.value || e.getAttribute('title') || '').trim().slice(0, 40)))]);
  });
  return out;
}"""


def goto_route(page, base, route):
    page.goto(f"{base}/?route={route}", wait_until="load")
    page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=15000)
    wait_settled(page, 350)


def tab_walk(page, limit=250):
    """Walks the Tab order forward from the top until the end of the page, then backward with
    Shift+Tab until the top. The end of the page is where the focus leaves it (the browser's own
    controls: the active element becomes the body in Chromium and WebKit) or stays put (headless
    Firefox). A key seen twice in one direction is a cycle (the focus wrapped). Returns the stops
    of both directions and how each walk ended: a stop that never ends is a keyboard trap."""
    stops, seen, ends = [], set(), []
    page.evaluate("() => { document.activeElement?.blur?.(); window.scrollTo(0, 0) }")
    for direction in ("Tab", "Shift+Tab"):
        last, end, turn = None, "limit", set()
        for _ in range(limit):
            page.keyboard.press(direction)
            a = page.evaluate(FOCUS_PROBE)
            if a is None:
                end = "left"
                break
            if a["key"] == last:
                end = "stuck at the end"
                break
            last = a["key"]
            if a["key"] in turn:
                end = "cycle"
                break
            turn.add(a["key"])
            if a["key"] not in seen:
                seen.add(a["key"])
                stops.append(a)
        ends.append(end)
        if direction == "Tab" and end == "limit":
            break
    return stops, ends


def mark_focus(page, name: str):
    """Marks the DOM node that has focus now, so the same node can be recognised later."""
    ok = page.evaluate(
        """(n) => { const e = document.activeElement;
          if (!e || e === document.body) return false; e.dataset.focusMark = n; return true }""",
        name,
    )
    assert ok, "nothing has focus to mark"


def focus_is_marked(page, name: str) -> bool:
    return page.evaluate("(n) => document.activeElement?.dataset?.focusMark === n", name)


def focus_escape(page, keys, inside=lambda a: a["modal"]):
    """Presses the keys; returns a description of the first press after which focus is not inside
    the layer (or None when it never leaves)."""
    for key in keys:
        page.keyboard.press(key)
        a = page.evaluate(FOCUS_PROBE)
        if not a or not inside(a):
            return f"after {key}: {a['label'] if a else 'the page'}"
    return None


def infinite_animations(page):
    return page.evaluate(
        """() => document.getAnimations().filter(a => a.effect?.getComputedTiming().iterations === Infinity)
          .map(a => (a.effect.target?.className?.baseVal ?? a.effect.target?.className ?? a.effect.target?.id ?? '') + '')"""
    )


# Longest transition the design tokens leave under reduced motion: the fades are 60 to 80 ms
# (ui/src/lib/design/tokens.css), the moves are 0 ms.
REDUCED_MOTION_MAX_MS = 80

SLOW_MOTION = """(max) => [...document.querySelectorAll('body *')].filter(e => {
  const s = getComputedStyle(e);
  const ms = (x) => parseFloat(x) * (x.includes('ms') ? 1 : 1000);
  const td = s.transitionDuration.split(',').map(ms);
  const ad = s.animationName !== 'none' ? s.animationDuration.split(',').map(ms) : [0];
  return Math.max(...td, ...ad) > max;
}).slice(0, 5).map(e => e.tagName.toLowerCase() + '.' + String(e.className?.baseVal ?? e.className).slice(0, 40))"""


def unreachable_controls(page):
    """Walks the Tab order and returns (visible controls in it that the walk never reaches, the
    stops, how each direction ended)."""
    visible = page.evaluate(MARK_VISIBLE, FOCUSABLE_SELECTOR)
    stops, ends = tab_walk(page)
    reached = {s["key"] for s in stops}
    return [f"{i}:{label}" for i, label in visible if i not in reached], stops, ends



@pytest.mark.parametrize("route", WALK_ROUTES)
@pytest.mark.parametrize("browser_name", ENGINES)
def test_keyboard_walk_names_ring_and_reach(launch, origin, browser_name, route):
    ctx, page, guard = open_page(launch(browser_name), origin, "", viewport=(1440, 900), reduced_motion="no-preference")
    try:
        goto_route(page, origin, route)
        unreachable, stops, ends = unreachable_controls(page)
        assert "limit" not in ends, f"{route}: no end to the Tab walk after {len(stops)} stops ({ends}): a keyboard trap?"
        if route.startswith("settings/"):
            # A window over the app keeps the focus: round and round, never to the page behind (D-129).
            assert ends == ["cycle", "cycle"], f"{route}: the focus leaves the Settings window ({ends})"
        assert len(stops) >= 3, f"{route}: only {len(stops)} stops: {[s['label'] for s in stops]}"
        problems = []
        for s in stops:
            if not s["name"] and s["el"] not in ("textarea",):
                problems.append(f"no accessible name: {s['key']}:{s['label']}")
            if not s["ring"]:
                problems.append(f"no visible focus ring: {s['label']} ({s['outline']} / {s['shadow']})")
            if s["w"] < 2 or s["h"] < 2:
                problems.append(f"focus on a zero-size element: {s['label']}")
        assert not problems, f"{route}:\n  " + "\n  ".join(problems)
        # Every visible control in the Tab order is a stop (a roving group has one stop).
        assert not unreachable, f"{route}: visible controls the Tab key never reaches: {unreachable}"
        guard.check(route)
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_shift_tab_walks_back_and_the_focus_ring_survives_the_light_theme(launch, origin, browser_name):
    ctx, page, guard = open_page(launch(browser_name), origin, "", viewport=(1280, 720), theme="light", reduced_motion="no-preference")
    try:
        goto_route(page, origin, "lesson")
        for _ in range(6):
            page.keyboard.press("Tab")
        mark_focus(page, "forward")
        for _ in range(3):
            page.keyboard.press("Tab")
        assert not focus_is_marked(page, "forward"), "Tab did not move"
        for _ in range(3):
            page.keyboard.press("Shift+Tab")
        assert focus_is_marked(page, "forward"), "Shift+Tab does not undo Tab (another node has focus)"
        assert page.evaluate(FOCUS_PROBE)["ring"]
        guard.check()
    finally:
        ctx.close()


OUTLINE = "(s) => getComputedStyle(s ? document.querySelector(s) : document.activeElement).outlineStyle"


@pytest.mark.parametrize("browser_name", ENGINES)
def test_a_heading_focused_after_a_key_shows_the_ring(launch, origin, browser_name):
    """A script moves the focus to the heading of a new page: visible after a key, not after a click
    (D-125). A lesson hides its heading, so the title in the header shows it."""
    ctx, page, guard = open_page(launch(browser_name), origin, "", viewport=(1440, 900), reduced_motion="no-preference")
    try:
        goto_route(page, origin, "start")
        page.keyboard.press("Control+k")
        page.keyboard.type("slope")
        page.get_by_role("option").first.wait_for()
        page.keyboard.press("Enter")
        page.wait_for_function("() => document.activeElement?.matches('h1[data-page-heading]')")
        assert page.evaluate(OUTLINE, "[data-testid=header-title]") == "solid"
        page.locator("[data-testid=sidebar]").get_by_text("Review", exact=True).click()
        page.wait_for_function("() => document.activeElement?.matches('h1[data-page-heading]') && document.activeElement.textContent === 'Review'")
        assert page.evaluate(OUTLINE, None) == "none"
        assert page.evaluate(OUTLINE, "[data-testid=header-title]") == "none"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("size", [(1440, 800), (393, 800)], ids=["beside", "narrow"])
def test_the_button_to_the_end_covers_no_text(launch, origin, size):
    ctx, page, guard = open_page(launch("chromium"), origin, "", viewport=size)
    try:
        goto_route(page, origin, "lesson")
        page.locator("[data-testid=offline-chip]").first.click()
        page.locator("[data-testid=tutor-reply]").first.wait_for()
        wait_settled(page, 350)
        page.get_by_test_id("lesson-feed").evaluate("e => { e.scrollTop = 0 }")
        page.locator(".jump.shown").wait_for(state="attached")
        button, column = (page.locator(s).bounding_box() for s in ("[data-testid=jump-latest]", "[data-testid=lesson-feed] > .col"))
        if size[0] > 1000:
            assert button["x"] >= column["x"] + column["width"], "the button lies over the column"
        else:
            fade = page.locator(".jump.shown").evaluate("e => getComputedStyle(e, '::before').backgroundImage")
            assert "gradient" in fade, "nothing hides the text under the button"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- modal layers


def open_search(page):
    page.keyboard.press("Control+k")
    page.get_by_role("dialog", name="Search").wait_for(state="visible")


def open_notes(page):
    page.locator("[data-testid=open-notes]").click()


def open_plan_sheet(page):
    page.get_by_role("button", name="Edit plan").click()


LAYERS = [
    ("search", "lesson", open_search, "Control+k"),
    ("notes", "lesson&thread=t-sine", open_notes, None),
    ("plan sheet", "plan/route", open_plan_sheet, None),
]


@pytest.mark.parametrize("name,route,opener,_k", LAYERS, ids=[x[0] for x in LAYERS])
@pytest.mark.parametrize("viewport", [(393, 873), (1440, 900)], ids=["393", "1440"])
@pytest.mark.parametrize("browser_name", ENGINES)
def test_modal_layers_trap_close_and_return_focus(launch, origin, browser_name, viewport, name, route, opener, _k):
    touch = viewport[0] < 800
    ctx, page, guard = open_page(launch(browser_name), origin, "", viewport=viewport, touch=touch, reduced_motion="reduce")
    try:
        goto_route(page, origin, route)
        # The opener holds focus when it is pressed (a pointer press focuses a button except in
        # Safari); focus it first so the return target is well defined for every engine.
        if name == "search":
            page.locator("h1[data-page-heading]").focus()
        elif name == "notes":
            page.locator("[data-testid=open-notes]").focus()
        else:
            page.get_by_role("button", name="Edit plan").focus()
        mark_focus(page, "opener")
        opener(page)
        wait_settled(page, 400)
        if name == "notes":
            # Notes is a non-modal aside (NotesPanel): it stays mounted, inert and aria-hidden
            # while closed, and opens without a dialog. On a touch screen focus goes to the
            # heading; on a fine pointer it goes to the notes field.
            panel = page.locator("[data-testid=notes-panel]")
            expect(panel).to_have_attribute("data-state", "open")
            assert panel.get_attribute("aria-hidden") == "false"
            assert panel.evaluate("e => e.inert") is False
            assert page.locator("dialog[open]").count() == 0
            a = page.evaluate(FOCUS_PROBE)
            assert a and page.evaluate("document.activeElement.closest('[data-testid=notes-panel]') !== null"), (
                f"notes: focus did not move into the panel: {a}"
            )
            if touch:
                assert a["el"] == "h2", a
            else:
                assert a["testid"] == "notes-input", a
            page.keyboard.press("Escape")
            wait_settled(page, 400)
            expect(panel).to_have_attribute("data-state", "closed")
            assert panel.get_attribute("aria-hidden") == "true"
            assert panel.evaluate("e => e.inert") is True
            back = page.evaluate(FOCUS_PROBE)
            assert back is not None, "notes: focus was lost after Escape"
            assert focus_is_marked(page, "opener"), f"notes: Escape returned focus to {back['label']}, not to the opener"
            # Close returns focus to the opener as well, and the panel is inert again.
            opener(page)
            wait_settled(page, 400)
            expect(panel).to_have_attribute("data-state", "open")
            page.locator("[data-testid=notes-close]").click()
            wait_settled(page, 400)
            expect(panel).to_have_attribute("data-state", "closed")
            assert panel.get_attribute("aria-hidden") == "true"
            assert panel.evaluate("e => e.inert") is True
            back = page.evaluate(FOCUS_PROBE)
            assert back is not None, "notes: focus was lost after Close"
            assert focus_is_marked(page, "opener"), f"notes: Close returned focus to {back['label']}, not to the opener"
            guard.check()
            return
        layer = page.locator("dialog[open]")
        expect(layer).to_have_count(1)
        a = page.evaluate(FOCUS_PROBE)
        assert a and a["modal"], f"{name}: focus did not move into the layer: {a}"
        escape = focus_escape(page, ["Tab"] * 25 + ["Shift+Tab"] * 30)
        assert escape is None, f"{name}: focus escaped the layer {escape}"
        page.keyboard.press("Escape")
        wait_settled(page, 400)
        expect(page.locator("dialog[open]")).to_have_count(0)
        back = page.evaluate(FOCUS_PROBE)
        assert back is not None, f"{name}: focus was lost to the page after Escape"
        # Back on the opener (the search opener may be the keyboard shortcut: then the element that had focus).
        assert focus_is_marked(page, "opener"), f"{name}: focus returned to {back['label']}, not to the element that opened the layer"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_confirmation_dialog_traps_and_returns(launch, origin, browser_name):
    """Discarding a paused exam asks for confirmation: a centred dialog with a trap, Escape
    that keeps the attempt, and focus back on the Discard button."""
    ctx, page, guard = open_page(launch(browser_name), origin, "", viewport=(1440, 900), reduced_motion="reduce")
    try:
        goto_route(page, origin, "practice/training")
        page.get_by_role("button", name="Mixed check", exact=False).first.click()
        page.get_by_test_id("exam").wait_for()
        page.get_by_role("button", name="Exit").click()
        discard = page.get_by_test_id("paused-attempt").get_by_role("button", name="Discard")
        discard.focus()
        mark_focus(page, "discard")
        discard.press("Enter")
        page.get_by_role("dialog").wait_for(state="visible")
        wait_settled(page, 300)
        escape = focus_escape(page, ["Tab"] * 12 + ["Shift+Tab"] * 12)
        assert escape is None, f"focus escaped the confirmation {escape}"
        page.keyboard.press("Escape")
        wait_settled(page, 300)
        expect(page.locator("dialog[open]")).to_have_count(0)
        expect(page.get_by_test_id("paused-attempt")).to_have_count(1)
        assert focus_is_marked(page, "discard"), "focus did not return to the Discard button"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- zoom and reflow


ZOOM_ROUTES = ["lesson", "plan/map", "plan/route", "plan/confidence", "practice/review", "practice/training", "lab/solids",
               "library/sources", "skills/0", "settings/interface", "settings/data", "start"]


def lost_controls(page):
    """Visible controls whose box lies fully outside the horizontal viewport, outside a scroller."""
    return page.evaluate(
        """() => {
          const out = [];
          for (const e of document.querySelectorAll('a[href], button, input, select, textarea, [role=slider], [role=tab], [role=radio]')) {
            if (e.closest('[inert]') || e.closest('dialog:not([open])') || e.closest('[data-testid=sidebar][data-state=closed]')) continue;
            const r = e.getBoundingClientRect(), s = getComputedStyle(e);
            if (r.width === 0 || r.height === 0 || s.visibility === 'hidden') continue;
            if (r.left < -1 || r.right > innerWidth + 1) {
              let scroller = false;
              for (let p = e.parentElement; p; p = p.parentElement) {
                const ps = getComputedStyle(p);
                if (/(auto|scroll)/.test(ps.overflowX) && p.scrollWidth > p.clientWidth) { scroller = true; break }
              }
              if (!scroller) out.push((e.dataset.testid || e.tagName.toLowerCase()) + ' ' + Math.round(r.left) + '..' + Math.round(r.right));
            }
          }
          return out.slice(0, 8);
        }"""
    )


def clipped_text(page):
    """Elements that clip their own text: overflow hidden, wider content, no ellipsis, no title."""
    return page.evaluate(
        """() => {
          const out = [];
          for (const e of document.querySelectorAll('body *')) {
            if (e.closest('[inert]') || e.closest('dialog:not([open])')) continue;
            const s = getComputedStyle(e);
            if (s.display === 'none' || s.visibility === 'hidden') continue;
            if (!(e.childNodes.length && [...e.childNodes].some(n => n.nodeType === 3 && n.textContent.trim()))) continue;
            const clipsX = /(hidden|clip)/.test(s.overflowX);
            if (clipsX && e.clientWidth > 1 && e.scrollWidth > e.clientWidth + 2 && s.textOverflow !== 'ellipsis' && !/(auto|scroll)/.test(s.overflowX))
              out.push(e.tagName.toLowerCase() + '.' + String(e.className?.baseVal ?? e.className).slice(0, 40) + ' ' + e.scrollWidth + '>' + e.clientWidth);
          }
          return out.slice(0, 8);
        }"""
    )


@pytest.mark.parametrize("route", ZOOM_ROUTES)
@pytest.mark.parametrize("browser_name", ENGINES)
def test_zoom_200_layout_has_no_horizontal_scroll_and_loses_nothing(launch, origin, browser_name, route):
    # 200 % on a 1280x720 window is a 640x360 CSS viewport at two device pixels per CSS pixel.
    ctx, page, guard = open_page(launch(browser_name), origin, "", viewport=(640, 360), device_scale_factor=2, reduced_motion="reduce")
    try:
        goto_route(page, origin, route)
        assert page.evaluate("devicePixelRatio") == 2
        assert horizontal_overflow(page) == [], f"{route} at 200 %: horizontal overflow {horizontal_overflow(page)}"
        assert lost_controls(page) == [], f"{route} at 200 %: controls outside the viewport {lost_controls(page)}"
        assert clipped_text(page) == [], f"{route} at 200 %: clipped text {clipped_text(page)}"
        h1 = page.locator("h1[data-page-heading]:not([inert] *)")
        expect(h1).to_have_count(1)
        assert h1.bounding_box()["width"] > 0
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("route", ["lesson", "plan/route", "practice/review", "practice/training", "lab/solids", "settings/interface"])
@pytest.mark.parametrize("browser_name", ENGINES)
def test_text_resize_200_percent_loses_nothing(launch, origin, browser_name, route):
    """SC 1.4.4: the text size doubled (root font size 200 %) at a 1280x720 window."""
    ctx, page, guard = open_page(launch(browser_name), origin, "", viewport=(1280, 720), reduced_motion="reduce")
    try:
        goto_route(page, origin, route)
        page.evaluate("document.documentElement.style.setProperty('font-size','200%','important')")
        wait_settled(page, 300)
        assert page.evaluate("parseFloat(getComputedStyle(document.documentElement).fontSize)") >= 30
        assert horizontal_overflow(page) == [], f"{route} at 200 % text: horizontal overflow {horizontal_overflow(page)}"
        assert lost_controls(page) == [], f"{route} at 200 % text: controls outside the viewport {lost_controls(page)}"
        assert clipped_text(page) == [], f"{route} at 200 % text: clipped text {clipped_text(page)}"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- reduced motion


@pytest.mark.parametrize("browser_name", ENGINES)
def test_reduced_motion_everywhere(launch, origin, browser_name):
    ctx, page, guard = open_page(launch(browser_name), origin, "", viewport=(1440, 900), reduced_motion="reduce")
    try:
        assert page.evaluate("matchMedia('(prefers-reduced-motion: reduce)').matches")
        bad = []
        for route in ROUTES:
            goto_route(page, origin, route)
            infinite = infinite_animations(page)
            slow = page.evaluate(SLOW_MOTION, REDUCED_MOTION_MAX_MS)
            if infinite:
                bad.append(f"{route}: infinite animation {infinite}")
            if slow:
                bad.append(f"{route}: transition or animation over {REDUCED_MOTION_MAX_MS} ms {slow}")
        assert not bad, "\n".join(bad)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_motion_probes_see_motion_without_the_preference(launch, origin, browser_name):
    """The control for the test above: with motion allowed the same probe finds transitions over
    the limit, so an empty result under reduce means the preference works, not that the probe is
    blind. A planted endless animation is found as well."""
    ctx, page, guard = open_page(launch(browser_name), origin, "", viewport=(1440, 900), reduced_motion="no-preference")
    try:
        slow_somewhere = []
        for route in ROUTES:
            goto_route(page, origin, route)
            slow_somewhere += page.evaluate(SLOW_MOTION, REDUCED_MOTION_MAX_MS)
        assert slow_somewhere, "no element is slower than the reduced-motion limit even with motion allowed: the probe is blind"
        page.evaluate(
            """() => { const d = document.createElement('div'); d.id = 'spin'; d.style.cssText = 'width:4px;height:4px;background:red';
              document.body.append(d); d.animate([{opacity: 0}, {opacity: 1}], {duration: 500, iterations: Infinity}); }"""
        )
        assert infinite_animations(page), "a planted endless animation is not seen"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- semantic tables and landmarks

TABLE_PROBE = """() => [...document.querySelectorAll('table')].filter(t => {
  const r = t.getBoundingClientRect(); return r.width > 0 && r.height > 0 && !t.closest('[inert]');
}).map(t => ({
  label: (t.querySelector('caption')?.textContent || t.getAttribute('aria-label') || t.getAttribute('aria-labelledby') || '').trim(),
  role: t.getAttribute('role') || '',
  colHeaders: t.querySelectorAll('thead th[scope=col], thead th, tr:first-child th').length,
  rowHeaders: t.querySelectorAll('tbody th[scope=row], tbody th').length,
  cells: t.querySelectorAll('td').length,
  scopeless: [...t.querySelectorAll('th')].filter(h => !h.getAttribute('scope') && !h.closest('thead')).length,
}))"""

def open_lesson_table(page):
    page.locator("[data-testid=scene-table-toggle]").click()
    page.locator("[data-testid=scene-card] table, [data-testid=scene] table").wait_for()


def open_lab_table(page):
    page.get_by_role("button", name="Open data table").click()
    page.get_by_role("dialog", name="Data table").get_by_role("table").wait_for()


def open_confidence_table(page):
    """The table of confidence and correctness needs an answer given with a confidence."""
    origin = page.url.split("/?")[0].rstrip("/")
    open_lesson(page, origin, "ohm")
    task = pack("ohm")["tasks"][0]
    page.locator("[data-testid=evidence-confidence] [role=radio]").nth(3).click()
    enter(page, "ohm", task["answer"], right_value(task["answer"]))
    page.locator("[data-testid=feedback-correct]").wait_for()
    page.locator("[data-testid=sidebar]").get_by_role("button", name="Plan", exact=True).click()
    open_weekly(page, "confidence")
    page.get_by_test_id("calibration-table").get_by_role("table").wait_for()


# (route, what opens the table): the data tables of the app, all reached through real controls.
TABLE_CASES = [
    ("lesson", open_lesson_table),
    ("lab/solids", open_lab_table),
    ("lesson", open_confidence_table),
]


@pytest.mark.parametrize("browser_name", ENGINES)
def test_data_tables_are_semantic(launch, origin, browser_name):
    ctx, page, guard = open_page(launch(browser_name), origin, "", viewport=(1440, 900), reduced_motion="reduce")
    try:
        found = 0
        problems = []
        for route, opener in TABLE_CASES:
            goto_route(page, origin, route)
            opener(page)
            wait_settled(page, 300)
            tables = page.evaluate(TABLE_PROBE)
            assert tables, f"{route}: no visible table after opening it"
            for t in tables:
                found += 1
                if t["role"] in ("presentation", "none"):
                    problems.append(f"{route}: layout table")
                if not t["label"]:
                    problems.append(f"{route}: a data table without a caption or label")
                if t["colHeaders"] == 0:
                    problems.append(f"{route}: '{t['label']}' has no column headers")
                if t["cells"] and t["rowHeaders"] == 0:
                    problems.append(f"{route}: '{t['label']}' has no row headers")
                if t["scopeless"]:
                    problems.append(f"{route}: '{t['label']}' has {t['scopeless']} body th without scope")
        assert found >= len(TABLE_CASES), f"only {found} tables found"
        assert not problems, "\n".join(problems)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_landmarks_and_one_heading_per_route(launch, origin, browser_name):
    ctx, page, guard = open_page(launch(browser_name), origin, "", viewport=(1440, 900), reduced_motion="reduce")
    try:
        problems = []
        for route in ROUTES:
            goto_route(page, origin, route)
            info = page.evaluate(
                """() => ({ h1: document.querySelectorAll('h1:not([inert] *)').length, main: document.querySelectorAll('main, [role=main]').length,
                  nav: document.querySelectorAll('nav, [role=navigation]').length, lang: document.documentElement.lang,
                  title: document.title })"""
            )
            if info["h1"] != 1:
                problems.append(f"{route}: {info['h1']} level-one headings")
            if info["main"] != 1:
                problems.append(f"{route}: {info['main']} main landmarks")
            if info["nav"] < 1:
                problems.append(f"{route}: no navigation landmark")
            if info["lang"] != "en":
                problems.append(f"{route}: html lang is '{info['lang']}'")
            if not info["title"].strip() or info["title"].strip() == "Crastum" and route != "lesson":
                problems.append(f"{route}: page title '{info['title']}'")
        assert not problems, "\n".join(problems)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_axe_clean_at_zoom_200_and_320(launch, origin, browser_name):
    """axe on the main routes in the narrowest layouts (320 px wide, and the 200 % layout)."""
    for viewport, dpr in (((320, 640), 1), ((640, 360), 2)):
        ctx, page, guard = open_page(launch(browser_name), origin, "", viewport=viewport, device_scale_factor=dpr, reduced_motion="reduce")
        try:
            failures = []
            for route in ("lesson", "plan/route", "practice/training", "lab/solids", "settings/interface"):
                goto_route(page, origin, route)
                v = run_axe(page)
                if v:
                    failures.append(f"[{route} {viewport}] " + "; ".join(f"{x['id']}: {x['nodes'][:2]}" for x in v))
            assert not failures, "\n".join(failures)
            guard.check()
        finally:
            ctx.close()


# ---------------------------------------------------------------- the probes see planted failures


@pytest.mark.parametrize("browser_name", ENGINES)
def test_probes_detect_planted_failures(launch, origin, browser_name):
    """A probe that cannot fail proves nothing: plant a control without a focus ring, without a
    name, an overflowing box, clipped text and a layout table, and see each one reported."""
    ctx, page, guard = open_page(launch(browser_name), origin, "", viewport=(640, 360), reduced_motion="reduce")
    try:
        goto_route(page, origin, "lesson")
        page.evaluate(
            """() => {
              const host = document.querySelector('main') || document.body;
              const b = document.createElement('button'); b.id = 'planted'; b.type = 'button';
              b.style.setProperty('outline', 'none'); b.style.setProperty('box-shadow', 'none'); host.prepend(b);
              const wide = document.createElement('div'); wide.id = 'wide'; wide.style.cssText = 'position:absolute;top:0;left:0;width:900px;height:10px;background:red'; document.body.append(wide);
              const clip = document.createElement('p'); clip.id = 'clip'; clip.textContent = 'x'.repeat(200);
              clip.style.cssText = 'width:60px;overflow:hidden;white-space:nowrap'; host.append(clip);
              const t = document.createElement('table'); t.setAttribute('role', 'presentation');
              t.innerHTML = '<tr><td>a</td></tr>'; host.append(t);
            }"""
        )
        page.locator("#planted").focus()
        a = page.evaluate(FOCUS_PROBE)
        assert a["name"] == "" and not a["ring"], a
        assert horizontal_overflow(page) != []
        assert clipped_text(page) != []
        planted = [t for t in page.evaluate(TABLE_PROBE) if t["role"] == "presentation"]
        assert planted and not planted[0]["label"]
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_focus_and_motion_probes_detect_planted_failures(launch, origin, browser_name):
    """The same for the focus probes: a layer that lets Tab through, a focus that does not come
    back to the opener, an endless animation, and a control the Tab walk skips."""
    ctx, page, guard = open_page(launch(browser_name), origin, "", viewport=(1280, 720), reduced_motion="no-preference")
    try:
        goto_route(page, origin, "lesson")
        # 1. A non-modal "dialog" with one button: Tab leaves it, the escape check must say so.
        page.evaluate(
            """() => { const d = document.createElement('dialog'); d.setAttribute('open', ''); d.id = 'leaky';
              d.innerHTML = '<button id="inside" type="button">Inside</button>'; document.body.prepend(d); }"""
        )
        page.locator("#inside").focus()
        assert focus_escape(page, ["Tab"] * 40) is not None, "a layer that lets Tab through is not noticed"
        # 2. Focus that does not come back: the marked opener loses focus.
        page.locator("#inside").focus()
        mark_focus(page, "opener")
        page.evaluate("() => document.querySelector('button:not(#inside)')?.focus()")
        assert not focus_is_marked(page, "opener"), "a focus that did not return is not noticed"
        # 3. An endless animation.
        page.evaluate(
            """() => { const d = document.createElement('div'); d.id = 'spin'; d.style.cssText = 'width:4px;height:4px';
              document.body.append(d); d.animate([{opacity: 0}, {opacity: 1}], {duration: 500, iterations: Infinity}); }"""
        )
        assert infinite_animations(page), "an endless animation is not noticed"
        # 4. A visible control the Tab walk never reaches: focus on it is thrown away at once.
        goto_route(page, origin, "lesson")
        page.evaluate(
            """() => { const b = document.createElement('button'); b.id = 'skipped'; b.type = 'button'; b.textContent = 'Skipped';
              b.addEventListener('focus', () => b.blur()); (document.querySelector('main') || document.body).prepend(b); }"""
        )
        unreachable, _stops, _ends = unreachable_controls(page)
        assert any("Skipped" in u for u in unreachable), f"a skipped control is not noticed: {unreachable}"
    finally:
        ctx.close()

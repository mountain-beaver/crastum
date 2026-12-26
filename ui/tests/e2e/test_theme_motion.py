"""Themes (A2) and motion (A3)."""

from __future__ import annotations

import pytest

from support import BROWSERS, THEME_BG, THEME_KEY, open_app, shot, wait_settled

# Records the theme and background in the first animation frame, i.e. just before the first
# paint (browsers do not render before the head's stylesheets have loaded). Runs before any
# page script, so it sees what the learner would see first.
FIRST_PAINT_PROBE = """
(() => {
  requestAnimationFrame(() => {
    window.__firstPaint = { theme: document.documentElement.dataset.theme || '',
      bg: document.body ? getComputedStyle(document.body).backgroundColor : 'no body',
      appMounted: !!document.querySelector('[data-testid=shell]') };
  });
})();
"""


def ms(value: str) -> float:
    v = value.strip()
    return float(v[:-2]) if v.endswith("ms") else float(v[:-1]) * 1000


def params(*browsers):
    return [pytest.param(b, id=b, marks=pytest.mark.xdist_group(b)) for b in browsers]


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_theme_setting_persists_without_flash(launch, origin, shots, browser_name):
    # System prefers light: Auto must resolve to light, the default stays dark.
    ctx, page, guard = open_app(
        launch(browser_name), origin, viewport=(1280, 720), color_scheme="light", init_script=FIRST_PAINT_PROBE
    )
    try:
        fp = page.evaluate("window.__firstPaint")
        assert fp["bg"] == THEME_BG["dark"], f"default theme is not dark at first paint: {fp}"

        page.goto(origin + "/?route=settings/interface")
        page.wait_for_selector("[data-testid=shell][data-ready=true]")
        group = page.get_by_role("radiogroup", name="Theme")
        for choice, scheme in (("Light", "light"), ("Auto", "light"), ("Dark", "dark")):
            group.get_by_role("radio", name=choice).click()
            assert group.get_by_role("radio", name=choice).get_attribute("aria-checked") == "true"
            stored = page.evaluate(f"localStorage.getItem({THEME_KEY!r})")
            assert stored == choice.lower(), f"stored {stored!r}"
            page.reload(wait_until="load")
            page.wait_for_selector("[data-testid=shell][data-ready=true]")
            fp = page.evaluate("window.__firstPaint")
            assert fp["theme"] == choice.lower(), f"{choice}: theme at first paint {fp}"
            assert fp["bg"] == THEME_BG[scheme], f"{choice}: background at first paint {fp}"
            assert page.evaluate("getComputedStyle(document.body).backgroundColor") == THEME_BG[scheme]
            radio = page.get_by_role("radiogroup", name="Theme").get_by_role("radio", name=choice)
            assert radio.get_attribute("aria-checked") == "true", f"{choice} not selected after reload"
            shot(page, shots / f"theme/{browser_name}-settings-{choice.lower()}.png", guard)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_auto_follows_system(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, theme="auto", color_scheme="dark")
    try:
        assert page.evaluate("getComputedStyle(document.body).backgroundColor") == THEME_BG["dark"]
        page.emulate_media(color_scheme="light")
        page.wait_for_timeout(100)
        assert page.evaluate("getComputedStyle(document.body).backgroundColor") == THEME_BG["light"]
        guard.check()
    finally:
        ctx.close()


SHOT_ROUTES = ("lesson", "plan/map", "plan/route", "practice/training", "lab/solids", "library/sources",
               "skills/0", "settings/interface")


@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("viewport", [(1440, 900), (393, 873)], ids=["desktop", "phone"])
def test_theme_screenshots(launch, origin, shots, theme, viewport):
    ctx, page, guard = open_app(launch("chromium"), origin, viewport=viewport, theme=theme)
    try:
        for route in SHOT_ROUTES:
            page.goto(origin + f"/?route={route}")
            page.wait_for_selector("[data-testid=shell][data-ready=true]")
            assert page.evaluate("getComputedStyle(document.body).backgroundColor") == THEME_BG[theme]
            kind = "desktop" if viewport[0] > 1000 else "phone"
            shot(page, shots / f"theme/{kind}-{theme}-{route.replace('/', '-')}.png", guard)
        guard.check()
    finally:
        ctx.close()


test_theme_screenshots = pytest.mark.xdist_group("chromium")(test_theme_screenshots)


# ---------------------------------------------------------------- motion (A3)

MOTION_PROBE = """() => {
  const ms = v => v.split(',').map(s => s.trim().endsWith('ms') ? parseFloat(s) : parseFloat(s) * 1000);
  const root = getComputedStyle(document.documentElement);
  const tokens = Object.fromEntries(['--dur-fast','--dur-base','--dur-panel','--fade-fast','--fade-base','--fade-panel']
    .map(n => [n, root.getPropertyValue(n).trim()]));
  const out = [];
  for (const el of document.querySelectorAll('*')) {
    const s = getComputedStyle(el);
    const props = s.transitionProperty.split(',').map(p => p.trim());
    const durs = ms(s.transitionDuration);
    props.forEach((p, i) => {
      const d = durs[i % durs.length];
      if (d > 0) out.push({ el: el.tagName.toLowerCase() + (el.className && typeof el.className === 'string' ? '.' + el.className.split(' ')[0] : ''), prop: p, ms: d });
    });
  }
  return { tokens, transitions: out };
}"""

ALLOWED_PROPS = {
    "opacity", "transform", "translate", "scale", "rotate", "color", "background-color", "border-color",
    "outline-color", "fill", "stroke", "box-shadow", "visibility", "text-decoration-color", "caret-color",
    "overlay", "display",
    # Folding by grid rows (D-112).
    "grid-template-rows",
}


@pytest.mark.parametrize("browser_name", params(*BROWSERS))
def test_motion_tokens_and_reduced_motion(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900))
    try:
        probe = page.evaluate(MOTION_PROBE)
        t = probe["tokens"]
        assert ms(t["--dur-fast"]) == 120 and ms(t["--dur-base"]) == 160, t
        assert ms(t["--dur-panel"]) == 220, t
        bad = [x for x in probe["transitions"] if x["prop"] not in ALLOWED_PROPS]
        assert not bad, f"transitions on layout properties: {bad[:5]}"
        assert probe["transitions"], "no transitions at all: tokens not applied"
        guard.check()
    finally:
        ctx.close()

    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), reduced_motion="reduce")
    try:
        for state in ("open", "collapsed"):
            probe = page.evaluate(MOTION_PROBE)
            t = probe["tokens"]
            assert all(ms(t[n]) <= 1 for n in ("--dur-fast", "--dur-base", "--dur-panel")), t
            assert all(0 < ms(t[n]) <= 100 for n in ("--fade-fast", "--fade-base", "--fade-panel")), t
            long = [x for x in probe["transitions"] if (x["prop"] == "opacity" and x["ms"] > 100)
                    or (x["prop"] != "opacity" and x["prop"] != "visibility" and x["ms"] > 1)]
            assert not long, f"reduced motion keeps motion ({state}): {long[:5]}"
            page.keyboard.press("Control+b")
            wait_settled(page, 150)
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- reduced motion on layers (D-50)

# Samples the computed transform and opacity of the element at `sel` on every frame for 700 ms.
LAYER_SAMPLER = """(sel) => {
  window.__samples = [];
  const t0 = performance.now();
  (function tick() {
    const el = document.querySelector(sel);
    if (el) {
      const s = getComputedStyle(el);
      window.__samples.push({ t: performance.now() - t0, transform: s.transform, opacity: parseFloat(s.opacity),
        transitionProperty: s.transitionProperty });
    }
    if (performance.now() - t0 < 700) requestAnimationFrame(tick);
  })();
}"""


def sample(page, sel, action):
    """Start the sampler, run `action` (opens or closes a layer), return the frames recorded."""
    page.evaluate(LAYER_SAMPLER, sel)
    action()
    page.wait_for_timeout(800)
    return page.evaluate("window.__samples")


def assert_fade_only(frames, what):
    assert len(frames) >= 3, f"{what}: sampler saw {len(frames)} frames"
    transforms = {f["transform"] for f in frames}
    assert len(transforms) == 1, f"{what}: transform changes while the layer fades: {sorted(transforms)}"
    assert all("transform" not in f["transitionProperty"] for f in frames), f"{what}: transform is still transitioned"
    return transforms.pop()


def assert_short_fade(frames, what):
    """Opacity reaches 1 within about 100 ms of the first frame in which the layer exists."""
    t0 = frames[0]["t"]
    full = next((f["t"] for f in frames if f["opacity"] >= 0.999), None)
    assert full is not None and full - t0 <= 160, f"{what}: fade takes {None if full is None else full - t0:.0f} ms"


LAYER_CASES = [
    ("sheet-desktop", (1440, 900), "plan/route"),
    ("sheet-phone", (393, 873), "plan/route"),
    ("dialog", (1440, 900), "kit"),
    ("toast", (1440, 900), "kit"),
]


def open_layer(page, case):
    """The selector of the layer's panel and the action that opens it."""
    if case.startswith("sheet"):
        return "dialog[open] [data-testid=sheet-panel]", lambda: page.get_by_role("button", name="Edit plan").click()
    if case == "dialog":
        return "dialog[open] [data-testid=dialog-panel]", lambda: page.get_by_role("button", name="Open dialog").click()
    return "[data-testid=toast]", lambda: page.get_by_role("button", name="Show toast").click()


@pytest.mark.xdist_group("chromium")
@pytest.mark.parametrize("case,viewport,route", LAYER_CASES, ids=[c[0] for c in LAYER_CASES])
def test_reduced_motion_layers_only_fade(launch, origin, case, viewport, route):
    """With prefers-reduced-motion: reduce, sheets, dialogs and toasts do not translate or scale
    while they open (and sheets and dialogs while they close): their transform never changes and
    opacity reaches 1 within about 100 ms. The same probe sees movement without the preference."""
    touch = viewport[0] < 800
    ctx, page, guard = open_app(
        launch("chromium"), origin, viewport=viewport, route=route, reduced_motion="reduce", touch=touch
    )
    try:
        sel, action = open_layer(page, case)
        frames = sample(page, sel, action)
        fixed = assert_fade_only(frames, f"{case} open")
        if case.startswith("sheet") or case == "toast":
            assert fixed == "none", f"{case}: panel is offset at rest or while opening: {fixed}"
        assert_short_fade(frames, f"{case} open")
        if case != "toast":
            page.keyboard.press("Escape")
            page.wait_for_timeout(400)
            action()
            page.wait_for_timeout(300)
            closing = sample(page, sel, lambda: page.keyboard.press("Escape"))
            assert assert_fade_only(closing, f"{case} close") == fixed
        guard.check()
    finally:
        ctx.close()

    # Control: without the preference the same panel moves, so the probe can see movement.
    ctx, page, guard = open_app(launch("chromium"), origin, viewport=viewport, route=route, touch=touch)
    try:
        sel, action = open_layer(page, case)
        frames = sample(page, sel, action)
        assert len({f["transform"] for f in frames}) > 1, f"{case}: no movement seen without reduced motion"
    finally:
        ctx.close()

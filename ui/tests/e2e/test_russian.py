"""The interface in Russian (D-104): every screen fits a phone and a desktop with nothing cut off,
and says itself in Russian. Lesson content stays in the language it was written in."""

from __future__ import annotations

import re

import pytest
from support import ROUTES, horizontal_overflow, open_app, shot, wait_settled

RUSSIAN = """for (const [k, v] of [['language', 'ru-RU'], ['languages', ['ru-RU', 'ru']]])
  Object.defineProperty(Navigator.prototype, k, { get: () => v, configurable: true })"""

# Text cut off by its own box or its button, and buttons that lie over each other's text.
CUT = """() => {
  const out = []
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
  while (walk.nextNode()) {
    const text = walk.currentNode.data.trim()
    const el = walk.currentNode.parentElement
    if (!text || !el || el.closest('[inert], [aria-hidden=true], .sr-only, svg, canvas, script, style')) continue
    const s = getComputedStyle(el)
    const box = el.getBoundingClientRect()
    if (s.visibility === 'hidden' || box.width < 2 || box.height < 2) continue
    const range = document.createRange()
    range.selectNodeContents(walk.currentNode)
    const r = range.getBoundingClientRect()
    for (let p = el; p && p !== document.body; p = p.parentElement) {
      const ps = getComputedStyle(p)
      const stop = p.matches('button, a, label, [role=radio], [role=option]')
      const hides = ps.overflowX === 'hidden' || ps.overflowX === 'clip'
      const b = p.getBoundingClientRect()
      if (ps.overflowX === 'auto' || ps.overflowX === 'scroll' || b.width < 2) break
      if ((stop || hides) && (r.right > b.right + 1 || r.left < b.left - 1)) { out.push(`${text.slice(0, 60)} (${p.tagName.toLowerCase()}.${p.className})`); break }
      if (stop) break
    }
  }
  return [...new Set(out)]
}"""

# Whole English phrases of the interface: two or more Latin words and no Cyrillic.
LATIN = """() => [...new Set([...document.querySelectorAll('body *')].flatMap((e) =>
  [...e.childNodes].filter((n) => n.nodeType === 3 && e.getBoundingClientRect().width > 1 && !e.closest('script, style')).map((n) => n.data.trim())
))].filter((s) => /[A-Za-z]{2,}\\s+[A-Za-z]{2,}/.test(s) && !/[\\u0400-\\u04ff]/.test(s))"""

SCREENS = [r for r in ROUTES if not r.startswith("kit")]


def russian(launch, origin, route, viewport, theme="dark"):
    return open_app(launch("chromium"), origin, viewport=viewport, route=route, theme=theme, touch=viewport[0] < 800, init_script=RUSSIAN)


@pytest.mark.parametrize("viewport", [(393, 873), (1440, 900)], ids=["393", "1440"])
@pytest.mark.parametrize("route", SCREENS)
def test_russian_fits_every_screen(launch, origin, shots, route, viewport):
    theme = "light" if viewport[0] > 800 else "dark"
    ctx, page, guard = russian(launch, origin, route, viewport, theme)
    try:
        wait_settled(page)
        assert page.evaluate("document.documentElement.lang") == "ru"
        assert not horizontal_overflow(page), horizontal_overflow(page)
        shot(page, shots / f"ru/{route.replace('/', '-')}-{viewport[0]}-{theme}.png", guard)
        assert page.evaluate(CUT) == []
        (shots / "ru").mkdir(parents=True, exist_ok=True)
        (shots / f"ru/{route.replace('/', '-')}-{viewport[0]}.txt").write_text("\n".join(page.evaluate(LATIN)))
        heading = page.locator("h1").first.inner_text()
        assert re.search("[\u0400-\u04ff]", heading) or route.startswith("lesson"), heading
        guard.check()
    finally:
        ctx.close()


def open_layers(page, route, act):
    """The layers a screen opens: their texts are longer in Russian too."""
    act(page)
    wait_settled(page, 400)


LAYERS = {
    "palette": ("start", lambda p: p.keyboard.press("Control+k")),
    "plan-edit": ("plan/route", lambda p: p.get_by_test_id("plan-strip").get_by_role("button").first.click()),
    "plan-topic": ("plan/map", lambda p: p.locator("[data-testid=plan-view] [data-id]").first.click()),
    "exam": ("practice/review", lambda p: p.get_by_role("button", name="\u042d\u043a\u0437\u0430\u043c\u0435\u043d").click()),
    "settings-list": ("settings/home", lambda p: None),
    "lesson-notes": ("lesson", lambda p: p.locator("[data-testid=open-notes]").click()),
}


@pytest.mark.parametrize("viewport", [(393, 873), (1440, 900)], ids=["393", "1440"])
@pytest.mark.parametrize("name", LAYERS)
def test_russian_fits_the_layers(launch, origin, shots, name, viewport):
    route, act = LAYERS[name]
    theme = "dark" if viewport[0] > 800 else "light"
    ctx, page, guard = russian(launch, origin, route, viewport, theme)
    try:
        open_layers(page, route, act)
        shot(page, shots / f"ru/layer-{name}-{viewport[0]}-{theme}.png", guard)
        assert not horizontal_overflow(page), horizontal_overflow(page)
        assert page.evaluate(CUT) == []
        guard.check()
    finally:
        ctx.close()

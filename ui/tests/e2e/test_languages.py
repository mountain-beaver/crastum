"""The interface in every language (D-104): every screen fits a phone and a desktop
with nothing cut off, and says itself in that language. Lesson content that is not translated stays
in the language it was written in."""

from __future__ import annotations

import json
import re

import pytest
from support import ROOT, ROUTES, goto, horizontal_overflow, open_app, shot, wait_settled

I18N = ROOT / "ui" / "src" / "lib" / "i18n"
SYSTEMS = {"en": "en-US", "ru": "ru-RU", "de": "de-DE", "es": "es-MX", "pt-BR": "pt-BR"}
NAMES = ["English", "\u0420\u0443\u0441\u0441\u043a\u0438\u0439", "Deutsch", "Espa\u00f1ol", "Portugu\u00eas (Brasil)"]
ENTRY = re.compile(r"""^\s*'([\w.-]+)':\s*(?:'((?:\\.|[^'\\])*)'|"((?:\\.|[^"\\])*)")""", re.M)
VIEWPORTS = [(393, 873), (1440, 900)]
WIDTHS = [str(v[0]) for v in VIEWPORTS]


def system(tag: str) -> str:
    return f"""for (const [k, v] of [['language', {json.dumps(tag)}], ['languages', [{json.dumps(tag)}]]])
  Object.defineProperty(Navigator.prototype, k, {{ get: () => v, configurable: true }})"""


# Text cut off by its own box or its button, and buttons that lie over each other's text. The name
# in the header may end in an ellipsis: the heading below it says it in full.
CUT = """() => {
  const out = []
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
  while (walk.nextNode()) {
    const text = walk.currentNode.data.trim()
    const el = walk.currentNode.parentElement
    if (!text || !el || el.closest('[inert], [aria-hidden=true], .sr-only, svg, canvas, script, style, [data-testid=header-title]')) continue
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

# The texts on the screen, for a comparison with the English catalog.
TEXTS = """() => {
  const out = new Set()
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
  while (walk.nextNode()) {
    const el = walk.currentNode.parentElement
    if (el && el.getBoundingClientRect().width > 1 && !el.closest('script, style')) out.add(walk.currentNode.data.trim())
  }
  return [...out]
}"""

SCREENS = [r for r in ROUTES if not r.startswith("kit")] + ["course/derivative"]


# Content that exists in English only: the sources of the library, the cards of the tutor and, beyond
# Russian, the sample lesson.
ENGLISH = {"course-task": {"Slope"}, "library/sources": None, "skills/0": {"Placement check"}, "skills/3": {"Spaced review"}}


def catalog(language: str) -> dict[str, str]:
    entries: dict[str, str] = {}
    for file in sorted((I18N / language).glob("*.ts")):
        for key, single, double in ENTRY.findall(file.read_text(encoding="utf-8")):
            entries[key] = (single or double).replace("\\'", "'")
    assert len(entries) > 200, f"the {language} catalog was not read"
    return entries


def english_left(page, language: str) -> list[str]:
    """Texts on the screen that are still the words of the English catalog."""
    english, own = catalog("en"), catalog(language)
    changed = {text for key, text in english.items() if own.get(key, text) != text} - set(own.values())
    return sorted(changed & set(page.evaluate(TEXTS)))


def open_in(launch, origin, language, route, viewport, theme="dark"):
    return open_app(launch("chromium"), origin, viewport=viewport, route=route, theme=theme, touch=viewport[0] < 800,
                    init_script=system(SYSTEMS[language]))


def expect_fits(page, language):
    assert page.evaluate("document.documentElement.lang") == language
    assert not horizontal_overflow(page), horizontal_overflow(page)
    assert page.evaluate(CUT) == []


@pytest.mark.parametrize("viewport", VIEWPORTS, ids=WIDTHS)
@pytest.mark.parametrize("route", SCREENS)
@pytest.mark.parametrize("language", SYSTEMS)
def test_every_screen_fits(launch, origin, shots, language, route, viewport):
    theme = "light" if viewport[0] > 800 else "dark"
    ctx, page, guard = open_in(launch, origin, language, route, viewport, theme)
    try:
        wait_settled(page)
        shot(page, shots / f"{language}/{route.replace('/', '-')}-{viewport[0]}-{theme}.png", guard)
        expect_fits(page, language)
        allowed = ENGLISH.get(route, set())
        assert allowed is None or set(english_left(page, language)) <= allowed
        guard.check()
    finally:
        ctx.close()


def exam(page, language):
    page.get_by_role("button", name=catalog(language)["practice.kind.exam"]).click()


def drawer(page, _):
    if page.locator("[data-testid=sidebar]").get_attribute("inert") is not None or page.viewport_size["width"] < 800:
        page.keyboard.press("Control+b")


def folder(page, language):
    """A folder of the learner, opened as its page."""
    drawer(page, language)
    wait_settled(page)
    page.get_by_role("button", name=catalog(language)["shell.place.new"]).first.click()
    page.get_by_test_id("folder-name").fill("Algebra 2")
    page.get_by_test_id("folder-date").fill("2030-05-17")
    wait_settled(page)
    expect_fits(page, language)
    page.get_by_test_id("folder-save").click()
    page.get_by_test_id("folder-save").wait_for(state="hidden")
    if not page.get_by_test_id("sidebar").is_visible():
        drawer(page, language)
    page.get_by_test_id("sidebar").get_by_text("Algebra 2", exact=True).click()
    page.get_by_test_id("folder-actions").wait_for()


def course_task(page, _):
    """A task of a built-in lesson, checked while it is empty: its label, button and answer line."""
    card = page.get_by_test_id("course-task").first
    card.scroll_into_view_if_needed()
    check = card.get_by_test_id("course-check")
    if check.count():
        check.first.click()


def review(page, language):
    page.get_by_role("button", name=catalog(language)["practice.pick.start"]).first.click()


# The layers a screen opens: their texts are longer in other languages too.
LAYERS = {
    "palette": ("start", lambda p, _: p.keyboard.press("Control+k")),
    "plan-edit": ("plan/route", lambda p, _: p.get_by_test_id("plan-strip").get_by_role("button").first.click()),
    "plan-topic": ("plan/map", lambda p, _: p.locator("[data-testid=plan-view] [data-id]").first.click()),
    "review": ("practice/review", review),
    "course-task": ("course/derivative", course_task),
    "exam": ("practice/review", exam),
    "settings-list": ("settings/home", lambda p, _: None),
    "lesson-notes": ("lesson", lambda p, _: p.locator("[data-testid=open-notes]").click()),
    "sidebar": ("start", drawer),
    "folder": ("start", folder),
}


@pytest.mark.parametrize("viewport", VIEWPORTS, ids=WIDTHS)
@pytest.mark.parametrize("name", LAYERS)
@pytest.mark.parametrize("language", SYSTEMS)
def test_every_layer_fits(launch, origin, shots, language, name, viewport):
    route, act = LAYERS[name]
    theme = "dark" if viewport[0] > 800 else "light"
    ctx, page, guard = open_in(launch, origin, language, route, viewport, theme)
    try:
        act(page, language)
        wait_settled(page, 600)
        shot(page, shots / f"{language}/layer-{name}-{viewport[0]}-{theme}.png", guard)
        expect_fits(page, language)
        assert set(english_left(page, language)) <= ENGLISH.get(name, set())
        guard.check()
    finally:
        ctx.close()


def test_the_picker_lists_every_language_and_each_one_is_kept(launch, origin):
    """The learner goes through the list; the choice is there after a reload, without a word of
    another language on the first screen."""
    ctx, page, guard = open_app(launch("chromium"), origin, viewport=(393, 873), route="settings/interface", touch=True)
    try:
        choice = page.locator("[data-setting=language] select")
        assert choice.locator("option").all_inner_texts()[1:] == NAMES
        for code in ["de", "es", "pt-BR", "ru", "en", "pt-BR"]:
            choice.select_option(code)
            page.wait_for_function("l => document.documentElement.lang === l", arg=code)
            assert page.locator("h1:not([inert] *)").first.inner_text() == catalog(code)["settings.section.interface"]
        goto(page, origin, "settings/interface")
        assert page.evaluate("document.documentElement.lang") == "pt-BR"
        assert choice.input_value() == "pt-BR"
        guard.check()
    finally:
        ctx.close()

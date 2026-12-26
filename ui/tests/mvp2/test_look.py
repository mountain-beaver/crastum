"""Delight test, check 5: the learner switches the theme and the language in Settings, sees the
change at once, finds both kept after a restart, and every screen fits in each look
(docs/mvp-v2/PRODUCT_SPEC.md, section 7)."""

from __future__ import annotations

import re

import pytest
from mvp2_support import (
    ALL,
    T,
    VIEWPORTS,
    connect_model,
    goto,
    open_desktop,
    restart,
    settle,
    shot,
    wait_done,
)
from support import LESSON_TITLE, ROOT, THEME_BG
from test_ask import start_topic
from test_sine import open_sine_from_sidebar

I18N = ROOT / "ui" / "src" / "lib" / "i18n"
ENTRY = re.compile(r"""^\s*'([\w.-]+)':\s*(?:'((?:\\.|[^'\\])*)'|"((?:\\.|[^"\\])*)")""", re.M)
LANGUAGE_NAME = {"en": "English", "ru": "Русский"}
THEME_OPTION = {"dark": 1, "light": 2}  # the first option of the control is "auto"

NAVIGATION = ["[data-testid=sidebar]", "[data-testid=settings-rail]", "[data-testid=header]", "[data-testid=settings-header]"]
CONTROLS = [f"{at} {s}" for at in ("#main", "#settings-main") for s in ("h1", "h2", "h3", "button", "label", "dt", "[role=radio]")]
# Titles of topics, the learner's and the built-in ones: content, in the language it was written.
CONTENT = "[data-testid=topic-row], [data-testid=builtin-topic], [data-testid=start-topic], .katex"

# Screens reached by their route, with what says the screen has loaded.
ROUTED = [
    ("review", "practice/review", "#main h1"),
    ("plan", "plan/map", "#main h1"),
    ("lab", "lab/sine", "#main h1"),
    ("settings-models", "settings/models", "[data-testid=answers-now][data-state=answering]"),
    ("settings-data", "settings/data", "[data-testid=sync-status][data-state=off]"),
    ("settings-privacy", "settings/privacy", "[data-testid=privacy-lead] p"),
]
QUESTION = "How do I add one quarter and one half?"
REPLY = "Make the denominators match: $\\frac14 + \\frac24 = \\frac34$."


def catalog(language: str) -> dict[str, str]:
    entries: dict[str, str] = {}
    for file in sorted((I18N / language).glob("*.ts")):
        for key, single, double in ENTRY.findall(file.read_text(encoding="utf-8")):
            entries[key] = (single or double).replace("\\'", "'")
    assert len(entries) > 200, f"the {language} catalog was not read"
    return entries


def english_left(page, selectors: list[str]) -> list[str]:
    """Texts on a Russian screen that are still the words of the English catalog."""
    english, russian = catalog("en"), catalog("ru")
    words = {v for k, v in english.items() if re.search("[A-Za-z]{2}", v) and russian.get(k) != v}
    seen = page.evaluate(
        """([selectors, content]) => selectors.flatMap((s) => [...document.querySelectorAll(s)]).flatMap((root) => {
          const texts = []
          const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
          while (walk.nextNode()) {
            const holder = walk.currentNode.parentElement
            const text = walk.currentNode.data.replace(/\\s+/g, ' ').trim()
            if (text && !holder.closest(content)) texts.push(text)
          }
          return texts
        })""",
        [selectors, CONTENT],
    )
    assert any(re.search("[\u0400-\u04ff]", text) for text in seen), "no Russian text where it was looked for"
    # The groups of the built-in topics are navigation too, in the catalog or not.
    groups = page.locator("[data-testid=sidebar] [data-testid=subject-fold]").all_text_contents()
    latin = {name.strip() for name in groups if not re.search("[\u0400-\u04ff]", name)}
    titles = page.locator("[data-testid=sidebar] [data-testid=builtin-open] .title").all_text_contents()
    content = {LESSON_TITLE, *(title.strip() for title in titles)}
    return sorted((set(seen) & words - content) | latin)


def set_theme(page, theme: str):
    page.locator("[data-setting=theme] [role=radio]").nth(THEME_OPTION[theme]).click()


def set_language(page, language: str):
    page.locator("[data-setting=language] select").select_option(label=LANGUAGE_NAME[language])


def expect_look(page, theme: str, language: str):
    """The learner sees the colours of the theme and a page in their language."""
    page.wait_for_function(
        """([theme, lang, bg]) => document.documentElement.dataset.theme === theme
            && document.documentElement.lang === lang
            && getComputedStyle(document.body).backgroundColor === bg""",
        arg=[theme, language, THEME_BG[theme]],
        timeout=T,
    )


def expect_text(page, testid: str, text: str):
    page.locator(f"[data-testid={testid}]", has_text=text).wait_for(timeout=T)


def expect_sidebar(page, language: str):
    """The learner reads the sidebar in their language."""
    words = catalog(language)
    for area in ("practice", "plan", "lab"):
        expect_text(page, f"nav-{area}", words[f"shell.route.{area}"])
    expect_text(page, "sidebar", words["shell.newSession"])


@pytest.mark.parametrize("browser_name", ALL)
def test_theme_and_language_change_at_once_and_survive_a_restart(
    launch, host, host_factory, run_dir, browser_name
):
    """The learner tries both themes and languages, keeps light and Russian and restarts."""
    ctx, page, guard = open_desktop(launch(browser_name), host, route="settings/interface")
    expect_look(page, "dark", "en")  # what the app starts with
    for theme, language in (("light", "ru"), ("dark", "en"), ("light", "ru")):
        set_theme(page, theme)
        set_language(page, language)
        expect_look(page, theme, language)
        expect_text(page, "settings-nav-interface", catalog(language)["settings.section.interface"])
        words = catalog(language)
        # The rail says Settings, the bar beside it the section (D-129).
        expect_text(page, "settings-rail", words["settings.title"])
        expect_text(page, "settings-header", words["settings.section.interface"])
    english = set(english_left(page, NAVIGATION + CONTROLS))
    page.locator("[data-testid=settings-close]").click()
    expect_sidebar(page, "ru")
    shot(page, run_dir, f"look-chosen-{browser_name}")
    guard.check("look")

    host = restart(ctx, host, host_factory)
    ctx, page, guard = open_desktop(launch(browser_name), host, route="start")
    expect_look(page, "light", "ru")
    expect_sidebar(page, "ru")
    english |= set(english_left(page, NAVIGATION))
    goto(page, "settings/interface")
    expect_look(page, "light", "ru")
    checked = page.locator("[data-setting=theme] [role=radio]").nth(THEME_OPTION["light"])
    assert checked.get_attribute("aria-checked") == "true"
    shot(page, run_dir, f"look-restarted-{browser_name}")
    guard.check("look after a restart")
    ctx.close()
    assert not english, f"English left on a Russian screen: {sorted(english)}"


def capture(page, run_dir, screen: str, look: tuple[str, str, int], selectors: list[str]) -> list[str]:
    """One cell of the matrix: saves the screen in this look for the review and returns the
    English left on it when it should be Russian."""
    theme, language, width = look
    settle(page)
    expect_look(page, theme, language)
    shot(page, run_dir, f"{screen}-{theme}-{language}-{width}")
    return english_left(page, selectors) if language == "ru" else []


@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("language", ["en", "ru"])
@pytest.mark.parametrize("viewport", VIEWPORTS)
def test_every_screen_fits_in_this_look(launch, host, open_model, run_dir, viewport, language, theme):
    """The learner walks through every screen in one theme, language and window width."""
    width = viewport[0]
    ctx, page, guard = open_desktop(launch("chromium"), host, viewport=viewport, route="settings/interface")
    set_theme(page, theme)
    set_language(page, language)
    expect_look(page, theme, language)
    connect_model(page, open_model)
    look, english = (theme, language, width), {}

    goto(page, "start")
    page.locator("[data-testid=start-input]").wait_for(timeout=T)
    english["start"] = capture(page, run_dir, "start", look, NAVIGATION + CONTROLS)
    open_model.script({"text": REPLY, "chunks": 3})
    start_topic(page, QUESTION)
    wait_done(page).locator(".katex").first.wait_for(timeout=T)
    english["topic"] = capture(page, run_dir, "topic", look, NAVIGATION)

    # The sine lesson is opened from the wide sidebar, then the window takes its width back.
    page.set_viewport_size({"width": 1440, "height": 900})
    open_sine_from_sidebar(page)
    page.set_viewport_size({"width": width, "height": viewport[1]})
    english["sine"] = capture(page, run_dir, "sine", look, NAVIGATION)

    for screen, route, ready in ROUTED:
        goto(page, route)
        page.locator(ready).first.wait_for(timeout=T)
        english[screen] = capture(page, run_dir, screen, look, NAVIGATION + CONTROLS)
    guard.check(f"every screen {theme} {language} {width}")
    ctx.close()
    left = {screen: words for screen, words in english.items() if words}
    assert not left, f"English left on a Russian screen: {left}"

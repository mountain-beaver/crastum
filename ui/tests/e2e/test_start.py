"""Start: one question opens a topic (docs/mvp-v2/DESIGN_SYSTEM.md 4.1, D-105)."""

from __future__ import annotations

import pytest

from support import BROWSERS, VIEWPORTS, active, horizontal_overflow, open_app, run_axe, shot, wait_settled

# Five rows to a subject, one subject at a time: slope, solved in the seed, gives its place to what
# is still open.
TOPICS = {"mathematics": ["sine", "parabola"], "physics": ["harmonic", "ohm"], "computing": ["binary-search", "powers-of-two"]}

SMALL_TARGETS = """() => [...document.querySelectorAll(
    'button, a[href], [role=tab], [role=switch], input, select, textarea, summary')]
  .filter(e => { const r = e.getBoundingClientRect(); const s = getComputedStyle(e);
    return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && !e.closest('[inert]')
      && !e.closest('[data-hit-exempt]') && e.type !== 'range' && (r.width < 43.5 || r.height < 43.5) })
  .slice(0, 6).map(e => `${e.tagName.toLowerCase()} "${(e.innerText || e.getAttribute('aria-label') || '').trim().slice(0, 30)}" ${Math.round(e.getBoundingClientRect().width)}x${Math.round(e.getBoundingClientRect().height)}`)"""


def params(browsers, *, viewports=None):
    out = []
    for b in browsers:
        for vp in viewports or [None]:
            args = (b, vp) if viewports else (b,)
            name = b + (f"-{vp[0]}x{vp[1]}" if vp else "")
            out.append(pytest.param(*args, id=name, marks=pytest.mark.xdist_group(b)))
    return out


def start(browser, origin, **kw):
    ctx, page, guard = open_app(browser, origin, route="start", **kw)
    page.wait_for_selector("[data-testid=start]")
    return ctx, page, guard


def choose(page, place):
    page.locator(f"[data-testid=start-subject][data-place={place}]").click()


def topics_of(page, place):
    choose(page, place)
    return page.locator("[data-testid=start-topic]").evaluate_all("rows => rows.map(r => r.dataset.topic)")


def route_of(page):
    return page.get_attribute("[data-testid=shell]", "data-route")


def thread_of(page):
    return page.get_attribute("[data-testid=shell]", "data-thread")


# ---------------------------------------------------------------- layout at every viewport


@pytest.mark.parametrize(("browser_name", "viewport"), params(BROWSERS, viewports=VIEWPORTS))
def test_start_layout(launch, origin, browser_name, viewport):
    ctx, page, guard = start(launch(browser_name), origin, viewport=viewport)
    try:
        wait_settled(page)
        assert route_of(page) == "start"
        assert page.title() == "New topic · Crastum"
        h1 = page.locator("#main h1[data-page-heading]")
        assert h1.inner_text() == "What do you want to understand?"
        field = page.get_by_role("textbox", name="What do you want to understand?")
        assert field.count() == 1 and field.is_visible()
        # The field is on the first screen at every size, landscape phones included.
        box = field.bounding_box()
        assert box["y"] >= 0 and box["y"] + box["height"] <= viewport[1], f"field off screen: {box}"
        assert page.locator("[data-testid=start-topic][data-topic=sine]").is_visible()
        for place, topics in TOPICS.items():
            assert topics_of(page, place) == topics, f"{place}: parabola is the next step of the plan"
            assert horizontal_overflow(page) == []
        # The stage: beside the list, above it on a narrow screen, at most a third of the screen.
        stage = page.locator("[data-testid=start-stage]").bounding_box()
        rows = page.locator("[data-testid=start-rows]").bounding_box()
        if viewport[0] <= 649:
            assert stage["y"] + stage["height"] <= rows["y"] and stage["height"] <= viewport[1] / 3 + 1, f"{stage} {rows}"
        else:
            assert stage["x"] >= rows["x"] + rows["width"] - 1, f"{stage} {rows}"
        # Connecting a model is for the desktop app: the web demo has no such card.
        assert page.locator("[data-testid=connect-card]").count() == 0
        assert horizontal_overflow(page) == []
        assert page.evaluate("document.querySelector('[data-testid=start] [data-flip]') !== null")
        # Start is a primary route (D-69): the header names the page, no crumb back to a lesson.
        assert page.locator("[data-testid=header] [data-testid=back-to-lesson]").count() == 0
        assert page.locator("[data-testid=header-title]").inner_text() == "New topic"
        guard.check(f"{viewport}")
    finally:
        ctx.close()


# ---------------------------------------------------------------- screenshots


@pytest.mark.parametrize("browser_name", params(("chromium",)))
def test_start_screenshots(launch, origin, shots, browser_name):
    for theme in ("dark", "light"):
        for vp in ((1440, 900), (393, 873)):
            ctx, page, guard = start(launch(browser_name), origin, viewport=vp, theme=theme)
            try:
                wait_settled(page)
                shot(page, shots / f"start/{theme}-{vp[0]}x{vp[1]}.png", guard)
                guard.check()
            finally:
                ctx.close()
    # The topic a question opens.
    for vp in ((1440, 900), (393, 873)):
        ctx, page, guard = start(launch(browser_name), origin, viewport=vp)
        try:
            page.locator("[data-testid=start-input]").fill("Motion pictures")
            page.keyboard.press("Enter")
            page.locator("[data-testid=own-topic]").wait_for()
            wait_settled(page)
            shot(page, shots / f"start/own-topic-{vp[0]}x{vp[1]}.png", guard)
            guard.check()
        finally:
            ctx.close()


# ---------------------------------------------------------------- keyboard: field, Enter, quick starts


QUESTION = "какая разница между атомом и протоном, и почему ядро не разваливается, если протоны отталкиваются?"


def new_topic(page):
    page.locator("[data-testid=sidebar]").get_by_role("button", name="New topic", exact=True).click()
    page.wait_for_selector("[data-testid=start]")


@pytest.mark.parametrize("browser_name", params(BROWSERS))
def test_start_keyboard(launch, origin, browser_name):
    ctx, page, guard = start(launch(browser_name), origin, viewport=(1440, 900))
    try:
        field = page.locator("[data-testid=start-input]")
        # Focus is in the field on open; an empty field sends nothing.
        assert active(page)["testid"] == "start-input", active(page)
        assert page.locator("[data-testid=start-submit]").is_disabled()
        page.keyboard.press("Enter")
        assert route_of(page) == "start"

        # Shift Enter makes a new line, Enter opens a topic of the learner's own.
        page.keyboard.type("French irregular verbs")
        page.keyboard.press("Shift+Enter")
        page.keyboard.type("in the past tense")
        assert field.input_value() == "French irregular verbs\nin the past tense"
        page.keyboard.press("Enter")
        page.locator("[data-testid=own-topic]").wait_for()
        assert page.locator("[data-testid=header-title]").inner_text() == "French irregular verbs in the past tense"
        assert page.locator("[data-testid=learner-message]").inner_text() == "French irregular verbs\nin the past tense"

        # Back through the sidebar entry: the field is empty and takes focus again (route change).
        new_topic(page)
        wait_settled(page)
        assert active(page)["testid"] == "start-input", active(page)
        assert field.input_value() == ""
        assert page.title() == "New topic · Crastum"

        # Words close to a built-in topic still open the learner's own topic, with a link to it.
        page.keyboard.type("voltage and current")
        page.keyboard.press("Enter")
        page.locator("[data-testid=own-topic]").wait_for()
        assert page.locator("[data-testid=closest-topic]").first.get_attribute("data-topic") == "ohm"
        # The exact title of a built-in topic opens that topic.
        new_topic(page)
        page.locator("[data-testid=start-input]").fill("Ohm’s law")
        page.keyboard.press("Enter")
        page.wait_for_selector("[data-testid=shell][data-thread=t-ohm]")

        # The list by keyboard: a subject word changes the rows and keeps focus, Tab reaches the
        # first row, the stage follows the focus and Enter opens the topic.
        new_topic(page)
        word = page.locator("[data-testid=start-subject][data-place=computing]")
        word.focus()
        page.keyboard.press("Enter")
        assert word.get_attribute("aria-pressed") == "true"
        assert page.evaluate("document.activeElement.dataset.place") == "computing", "focus stays on the word"
        stage = page.locator("[data-testid=start-stage]")
        assert stage.get_attribute("data-picture") == "binary-search"
        for _ in range(8):
            page.keyboard.press("Tab")
            if page.evaluate("document.activeElement.dataset.topic") == "powers-of-two":
                break
        assert stage.get_attribute("data-picture") == "powers-of-two"
        page.keyboard.press("Shift+Tab")
        assert stage.get_attribute("data-picture") == "binary-search"
        page.keyboard.press("Enter")
        page.wait_for_selector("[data-testid=shell][data-route=lesson][data-thread=t-binary-search]")
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(BROWSERS))
def test_mode_is_chosen_in_the_field_and_kept(launch, origin, browser_name):
    ctx, page, guard = start(launch(browser_name), origin, viewport=(1440, 900))
    try:
        mode = page.locator("[data-testid=start-mode]")
        assert "Explain" in mode.inner_text()
        mode.click()
        page.get_by_role("menuitemradio", name="Guided").click()
        assert "Guided" in mode.inner_text()
        page.reload()
        page.wait_for_selector("[data-testid=start]")
        assert "Guided" in page.locator("[data-testid=start-mode]").inner_text()
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", [pytest.param(b, marks=pytest.mark.xdist_group(b)) for b in BROWSERS])
def test_question_opens_a_topic(launch, origin, browser_name):
    """Any question becomes a topic under "My topics" with the whole question in it, and it can be
    sent from there: no dead end, and nothing promised that does not happen."""
    ctx, page, guard = start(launch(browser_name), origin, viewport=(1440, 900))
    sidebar = page.locator("[data-testid=sidebar]")
    rows = sidebar.locator("[data-testid=topic-row]")
    try:
        assert rows.count() == 0
        page.locator("[data-testid=start-input]").fill(QUESTION)
        page.keyboard.press("Enter")
        own = page.locator("[data-testid=own-topic]")
        own.wait_for()
        first = thread_of(page)
        assert first.startswith("u-")
        title = page.locator("[data-testid=header-title]").inner_text()
        assert title.endswith("…") and len(title) <= 72 and QUESTION.startswith(title[:-1]), title
        assert "Other" in page.locator("[data-testid=header]").inner_text(), "an unfiled topic"
        assert own.locator("[data-testid=learner-message]").inner_text() == QUESTION
        assert page.locator("[data-testid=scene-canvas], [data-testid=choice], [data-testid=open-attempts]").count() == 0
        assert rows.count() == 1 and title in rows.first.inner_text()
        assert sidebar.locator("[aria-current=page]").count() == 1

        # A reload keeps the whole question, not only the title.
        page.wait_for_timeout(300)
        page.reload()
        own.wait_for()
        assert own.locator("[data-testid=learner-message]").inner_text() == QUESTION

        # The web demo has no model: the own topic says so plainly and promises no reply (the old
        # local ask button is gone by design).
        note = own.locator("[data-testid=connect-web]")
        note.wait_for()
        assert note.inner_text().strip() == "Models work in the desktop app. This web demo answers on the built-in topics only."
        assert page.locator("[data-testid=own-ask]").count() == 0
        assert own.locator("[data-testid=tutor-reply]").count() == 0
        assert own.get_by_text(QUESTION, exact=True).count() == 1
        assert page.get_by_role("dialog").count() == 0, "sending asks nothing in the web demo"

        # The same question again is a new topic; the newest comes first; search finds them.
        new_topic(page)
        page.locator("[data-testid=start-input]").fill("Search in a binary tree")
        page.keyboard.press("Enter")
        page.wait_for_function("id => document.querySelector('[data-testid=shell]').dataset.thread !== id", arg=first)
        assert rows.count() == 2 and "Search in a binary tree" in rows.first.inner_text()
        links = own.locator("[data-testid=closest-topic]")
        assert links.count() == 1 and links.first.get_attribute("data-topic") == "binary-search"
        links.first.click()
        page.wait_for_selector("[data-testid=shell][data-thread=t-binary-search]")
        page.keyboard.press("Control+k")
        dlg = page.get_by_role("dialog", name="Search")
        dlg.wait_for()
        page.keyboard.type("атомом")
        assert dlg.get_by_role("option").count() == 1
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", [pytest.param(b, marks=pytest.mark.xdist_group(b)) for b in BROWSERS])
@pytest.mark.parametrize("viewport", ((393, 873), (640, 360)), ids=("393", "640x360"))
def test_own_topic_small_screens(launch, origin, browser_name, viewport):
    ctx, page, guard = start(launch(browser_name), origin, viewport=viewport)
    try:
        page.locator("[data-testid=start-input]").fill("Motion pictures")
        page.keyboard.press("Enter")
        page.locator("[data-testid=own-topic]").wait_for()
        wait_settled(page)
        assert horizontal_overflow(page) == []
        box = page.locator("[data-testid=composer-input]").bounding_box()
        assert box["y"] + box["height"] <= viewport[1]
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(("chromium",)))
def test_start_resume_shows_lesson_state(launch, origin, browser_name):
    """The resume entry names the last lesson and where the learner stands in it (in-app, since
    lesson state lives in the window)."""
    ctx, page, guard = start(launch(browser_name), origin, viewport=(1440, 900))
    try:
        choose(page, "physics")
        page.locator("[data-testid=start-topic][data-topic=ohm]").click()
        page.wait_for_selector("[data-testid=scene-canvas]:is([data-draws], svg)")
        page.locator("[data-testid=check]").click()  # the scene where it opens: a wrong answer, the question stays open
        page.locator("[data-testid=feedback-wrong]").wait_for()
        page.locator("[data-testid=sidebar]").get_by_role("button", name="New topic", exact=True).click()
        page.wait_for_selector("[data-testid=start]")
        text = page.locator("[data-testid=start]").inner_text()
        assert "Ohm’s law" in text and "Question open · 1 try" in text, text
        page.locator("[data-testid=start-resume]").click()
        page.wait_for_function("() => document.querySelector('[data-testid=shell]').dataset.route === 'lesson'")
        assert thread_of(page) == "t-ohm"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- one start screen (D-69)


@pytest.mark.parametrize("browser_name", params(("chromium",)))
def test_start_has_one_design(launch, origin, browser_name):
    """An old `v=` link opens the same screen, without a preview scene."""
    ctx, page, guard = open_app(launch(browser_name), origin, route="start&v=c")
    try:
        page.wait_for_selector("[data-testid=start]")
        assert page.locator("[data-variant], [data-testid=start-preview]").count() == 0
        assert page.locator("[data-testid=start] [data-testid=scene-canvas]").count() == 0
        assert page.locator("[data-testid=start-topic]").count() == len(TOPICS["mathematics"])
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- the list and its stage


@pytest.mark.parametrize("browser_name", params(BROWSERS))
def test_stage_shows_the_row_and_only_it_moves(launch, origin, browser_name):
    ctx, page, guard = start(launch(browser_name), origin, viewport=(1440, 900))
    stage = page.locator("[data-testid=start-stage]")
    shown = stage.locator(":scope > .on")
    try:
        # Before any pointer: the next step of the plan.
        assert stage.get_attribute("data-picture") == "parabola"
        choose(page, "mathematics")
        page.locator("[data-testid=start-topic][data-topic=sine]").hover()
        assert stage.get_attribute("data-picture") == "sine"
        first = shown.inner_html()
        page.wait_for_timeout(250)
        assert shown.inner_html() != first, "the shown drawing runs"
        left = stage.locator(":scope > :not(.on)").inner_html()
        page.wait_for_timeout(250)
        assert stage.locator(":scope > :not(.on)").inner_html() == left, "the one leaving stands still"
        assert stage.locator(":scope > div").count() == 2
        # A lesson has no drawing: the mark of its subject.
        page.locator("[data-testid=start-lesson][data-lesson=derivative]").hover()
        assert stage.get_attribute("data-picture") == "mark-mathematics"
        assert shown.locator(".icon").is_visible()
        page.locator("[data-testid=start-models]").click()
        page.wait_for_selector("[data-testid=shell][data-route^=lab]")
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(("chromium",)))
def test_first_run_has_the_list_and_no_own_rows(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(393, 873), route="start", seeded=False)
    try:
        page.wait_for_selector("[data-testid=start]")
        wait_settled(page)
        assert page.locator("[data-testid=start-resume], [data-testid=start-review], [data-testid=start-next]").count() == 0
        assert page.locator("[data-testid=start-rows] button").count() == 5
        assert page.locator("[data-testid=start-stage]").get_attribute("data-picture") == "sine"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", params(("chromium",)))
def test_a_file_that_does_not_fit_says_so(launch, origin, browser_name):
    ctx, page, guard = start(launch(browser_name), origin)
    try:
        upload = page.locator("[data-testid=start-form] input[type=file]")
        upload.set_input_files(files=[{"name": "a.txt", "mimeType": "text/plain", "buffer": b"a\0b"}])
        alert = page.locator("[data-testid=start-form] [role=alert]")
        assert alert.inner_text() == "Choose a text file that fits in the question."
        assert page.locator("[data-testid=start-input]").input_value() == ""
        # Another file is the retry.
        upload.set_input_files(files=[{"name": "b.txt", "mimeType": "text/plain", "buffer": b"Why is the sky blue?"}])
        page.wait_for_function("() => document.querySelector('[data-testid=start-input]').value === 'Why is the sky blue?'")
        assert alert.count() == 0
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- touch


@pytest.mark.parametrize("browser_name", params(("chromium", "webkit")))
def test_start_touch(launch, origin, browser_name):
    ctx, page, guard = start(launch(browser_name), origin, viewport=(393, 873), touch=True)
    try:
        wait_settled(page)
        assert page.evaluate(SMALL_TARGETS) == []
        assert page.locator("kbd:visible").count() == 0
        # On touch screens the keyboard does not pop up over the lessons: the heading takes focus
        # after a route change, the field is one tap away.
        page.locator("[data-testid=start-topic][data-topic=sine]").tap()
        page.wait_for_selector("[data-testid=scene-canvas]:is([data-draws], svg)")
        page.locator("[data-testid=header-sidebar-toggle]").tap()
        page.locator("[data-testid=sidebar]").get_by_role("button", name="New topic", exact=True).tap()
        page.wait_for_selector("[data-testid=start]")
        wait_settled(page)
        a = active(page)
        assert a["heading"] and a["text"] == "What do you want to understand?", a
        # New topic again while already here: the field empties and the heading takes focus.
        page.locator("[data-testid=start-input]").fill("Learn conversational Spanish")
        page.locator("[data-testid=start-topic]").first.focus()
        page.locator("[data-testid=header-sidebar-toggle]").tap()
        page.locator("[data-testid=sidebar]").get_by_role("button", name="New topic", exact=True).tap()
        wait_settled(page)
        a = active(page)
        assert page.locator("[data-testid=start-input]").input_value() == ""
        assert a["heading"] and a["text"] == "What do you want to understand?", a
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- axe (E2)


@pytest.mark.parametrize("theme", ("dark", "light"))
@pytest.mark.parametrize("viewport", ((360, 800), (1440, 900)), ids=("360", "1440"))
@pytest.mark.xdist_group("chromium")
def test_axe_start(launch, origin, theme, viewport):
    ctx, page, guard = start(launch("chromium"), origin, viewport=viewport, theme=theme, bypass_csp=True)

    def check(name):
        wait_settled(page)
        v = run_axe(page)
        assert not v, f"[{name}] " + "\n".join(f"{x['id']}: {x['help']} {x['nodes']}" for x in v)

    try:
        check("opened")
        choose(page, "ai")
        check("another subject")
        page.locator("[data-testid=start-mode]").click()
        check("mode menu")
        page.keyboard.press("Escape")
        page.locator("[data-testid=start-input]").fill("Motion pictures")
        page.keyboard.press("Enter")
        page.locator("[data-testid=own-topic]").wait_for()
        check("own topic")
        guard.check()
    finally:
        ctx.close()

"""Lesson screen (docs/stages/D2.md C1–C7, lesson parts of E2, E3, E4 and E8)."""

from __future__ import annotations

from pathlib import Path

import pytest

from answers import enter, open_lesson, pack, reload, right_value, wrong_value
from support import SEED_NOTES
from support import BROWSERS, VIEWPORTS, active, goto, horizontal_overflow, open_app, run_axe, shot, wait_settled

SINE_READOUT = "sin 55° ≈ 0.82"
SINE_ATTACHMENT = "θ = 55° · sin θ = 0.819"
ATTACHMENT_OPEN = """() => { const a = document.querySelector('[data-testid=composer-attachment]');
  return !!a && a.parentElement.getBoundingClientRect().height >= a.getBoundingClientRect().height }"""
SCENE_TABLE = "[data-testid=scene-card] table, [data-testid=scene] table"

# Every topic with its thread, the readout at the start value and the number of choices (C7).
TOPICS = {
    "t-sine": ("Sine and the unit circle", "sin 55° ≈ 0.82", 4),
    "t-parabola": ("Shifting a parabola", "h = −1 · V = (−1, 0)", 3),
    "t-slope": ("Slope of a line", "m = 1 · y(2) = 2", 3),
    "t-harmonic": ("Harmonic motion", "φ = 35° · x/A = 0.574", 3),
    "t-ohm": ("Ohm’s law", "U = 8 V · I = 2 A", 3),
    "t-binary-search": ("Binary search", "n = 2 · N = 16", 3),
    "t-powers-of-two": ("Powers of two", "n = 3 · N = 8", 3),
}

# Counts requestAnimationFrame calls so a test can prove there are no frames at rest (C2).
RAF_COUNTER = """
(() => {
  const raf = window.requestAnimationFrame.bind(window);
  window.__rafCalls = 0;
  window.requestAnimationFrame = (cb) => { window.__rafCalls++; return raf(cb); };
})();
"""


# The translated texts of the built-in packs, by language.
READY = Path(__file__).resolve().parents[2] / "src/lib/lessons"


def per_browser(*browsers, viewports=None):
    out = []
    for b in browsers:
        for vp in viewports or [None]:
            args = (b, vp) if viewports else (b,)
            name = f"{b}-{vp[0]}x{vp[1]}" if viewports else b
            out.append(pytest.param(*args, id=name, marks=pytest.mark.xdist_group(b)))
    return out


def lesson(page, thread=None, origin=None):
    goto(page, origin, "lesson" + (f"&thread={thread}" if thread else ""))
    page.wait_for_selector("[data-testid=scene-canvas]:is([data-draws], svg)")


def rect(page, selector):
    return page.evaluate(
        "s => { const r = document.querySelector(s).getBoundingClientRect();"
        " return { x: r.left, y: r.top, r: r.right, b: r.bottom, w: r.width, h: r.height } }",
        selector,
    )


def overlaps(a, b, tol=0.5):
    return a["x"] < b["r"] - tol and b["x"] < a["r"] - tol and a["y"] < b["b"] - tol and b["y"] < a["b"] - tol


def readout(page):
    return " ".join(page.locator("[data-testid=scene-readout]").inner_text().split())


def rest_frames(page, ms=1000):
    """rAF calls and canvas draws during `ms` of rest."""
    return page.evaluate(
        """ms => new Promise(resolve => {
          const c = document.querySelector('[data-testid=scene-canvas]');
          const r0 = window.__rafCalls, d0 = Number(c.dataset.draws);
          setTimeout(() => resolve({ raf: window.__rafCalls - r0, draws: Number(c.dataset.draws) - d0 }), ms);
        })""",
        ms,
    )


def rest_raf(page, ms=1000):
    """requestAnimationFrame calls during `ms` of rest (the SVG wheel has no canvas draws)."""
    return page.evaluate(
        """ms => new Promise(resolve => {
          const r0 = window.__rafCalls;
          setTimeout(() => resolve(window.__rafCalls - r0), ms);
        })""",
        ms,
    )


# ---------------------------------------------------------------- layout at every viewport (C1, C5, E4)


@pytest.mark.parametrize("browser_name,viewport", per_browser(*BROWSERS, viewports=VIEWPORTS))
def test_lesson_layout(launch, origin, shots, browser_name, viewport):
    w, h = viewport
    touch = w < 800
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=viewport, route="lesson", touch=touch)
    try:
        page.wait_for_selector("[data-testid=scene-canvas]:is([data-draws], svg)")
        wait_settled(page)
        assert not horizontal_overflow(page), horizontal_overflow(page)

        # C1: one centred column of at most 820 px; learner right, tutor left.
        feed = rect(page, "[data-testid=lesson-feed]")
        col = rect(page, "[data-testid=lesson-feed] > [data-flip]")
        assert col["w"] <= 820.5, col
        assert abs((col["x"] - feed["x"]) - (feed["r"] - col["r"])) < 12, (feed, col)
        bubble = rect(page, "[data-testid=learner-message]")
        tutor = rect(page, "[data-testid=tutor-intro]")
        assert abs(bubble["r"] - col["r"]) < 1.5, (bubble, col)
        assert bubble["x"] > tutor["x"] + 20
        landscape = h <= 480
        if not landscape:
            assert abs(tutor["x"] - col["x"]) < 1.5, (tutor, col)
        # The composer and the feed share the column (both marked data-flip for the sidebar glide).
        foot = rect(page, "[data-testid=lesson-footer] > [data-flip]")
        assert abs(foot["x"] - col["x"]) < 1.5 and abs(foot["r"] - col["r"]) < 1.5, (foot, col)

        # C5: the composer never covers the question or the choices. The topic opens with its
        # whole model (DESIGN_SYSTEM.md 4.2); on a tall screen the question under it is visible
        # at once too (D1), elsewhere it is reached by scrolling.
        composer = rect(page, "[data-testid=composer]")
        feed = rect(page, "[data-testid=lesson-feed]")
        if (w, h) in ((1440, 900), (768, 1024)):
            assert page.evaluate("document.querySelector('[data-testid=lesson-feed]').scrollTop") == 0
            card = rect(page, "[data-testid=scene-card]")
            assert card["y"] >= feed["y"] and card["b"] <= feed["b"] + 0.5, f"the model {card} is cut by the feed {feed}"
        for sel in ("[data-testid=question] > p", "[data-testid=answers]"):
            if (w, h) != (768, 1024) or sel == "[data-testid=answers]":
                page.locator(sel).evaluate("e => e.scrollIntoView({ block: 'nearest' })")
                wait_settled(page, 150)
            feed = rect(page, "[data-testid=lesson-feed]")
            r = rect(page, sel)
            assert not overlaps(r, composer), f"{sel} {r} under the composer {composer}"
            assert r["y"] >= feed["y"] - 0.5 and r["b"] <= feed["b"] + 0.5, f"{sel} {r} outside the feed {feed}"

        # E4: landscape phone: compact header, one-line idle composer, the whole scene visible.
        if landscape:
            header = rect(page, "[data-testid=header]")
            assert abs(header["h"] - 40) < 0.5
            assert composer["h"] <= 60, f"idle composer {composer['h']} px tall"
            page.locator("[data-testid=lesson-feed]").evaluate("e => e.scrollTop = 0")
            wait_settled(page, 100)
            stage = rect(page, "[data-testid=scene-canvas]")
            feed = rect(page, "[data-testid=lesson-feed]")
            assert stage["h"] >= 100 and stage["y"] >= feed["y"] and stage["b"] <= feed["b"] + 0.5, (stage, feed)
            assert page.locator("[data-testid=composer-mode]").is_hidden()
            page.locator("[data-testid=composer-input]").focus()
            wait_settled(page, 100)
            assert page.locator("[data-testid=composer-mode]").is_visible(), "pills not reachable on focus"
            page.locator("[data-testid=composer-input]").blur()
        guard.check(f"{browser_name} {w}x{h}")
        if browser_name == "chromium":
            page.locator("[data-testid=lesson-feed]").evaluate("e => e.scrollTop = 0")
            shot(page, shots / f"lesson/{browser_name}-{w}x{h}.png", guard)
    finally:
        ctx.close()


# ---------------------------------------------------------------- scene (C2)


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_scene_slider_play_and_rest(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="lesson", init_script=RAF_COUNTER)
    try:
        page.wait_for_selector("[data-testid=scene-canvas]")
        wait_settled(page)
        # Sine is the wheel: an SVG picture with its readout in the stage and its accessible name.
        stage = page.locator("[data-testid=scene-canvas]")
        assert stage.evaluate("e => e.tagName.toLowerCase()") == "svg"
        assert "Angle 55 degrees, height 0.82" in stage.get_attribute("aria-label")
        slider = page.locator("[data-testid=scene-slider]")
        assert (slider.get_attribute("min"), slider.get_attribute("max"), slider.input_value()) == ("0", "360", "55")
        assert slider.get_attribute("aria-label") == "Angle in degrees"
        assert readout(page) == SINE_READOUT
        assert slider.get_attribute("aria-valuetext") == SINE_READOUT

        # No animation frames at rest.
        assert rest_raf(page) == 0, "frames at rest on the wheel"
        slider.focus()
        page.keyboard.press("ArrowRight")
        assert readout(page) == "sin 56° ≈ 0.83"

        # Heights at the quarter turns: 0, 1, 0, −1, 0.
        for deg, want in ((0, "sin 0° = 0"), (90, "sin 90° = 1"), (180, "sin 180° = 0"), (270, "sin 270° = −1"), (360, "sin 360° = 0")):
            slider.fill(str(deg))
            assert readout(page) == want, readout(page)
        slider.fill("55")

        # Play one turn: about 360° in 5.2 s with whole-degree steps; Pause stops it.
        values = page.evaluate(
            """() => new Promise(resolve => {
              const slider = document.querySelector('[data-testid=scene-slider]');
              document.querySelector('[data-testid=scene-play]').click();
              const out = []; const t0 = performance.now();
              const tick = () => { out.push([performance.now() - t0, Number(slider.value)]);
                if (performance.now() - t0 < 1000) requestAnimationFrame(tick); else resolve(out); };
              requestAnimationFrame(tick);
            })"""
        )
        (t0, v0), (t1, v1) = values[1], values[-1]
        speed = (v1 - v0) / ((t1 - t0) / 1000)
        assert 55 <= speed <= 85, f"{speed:.1f}°/s, expected about 69°/s: {values[:5]}…"
        assert all(float(v).is_integer() for _, v in values), f"fractional wheel steps: {values[:8]}"
        page.locator("[data-testid=scene-play]").click()
        assert page.locator("[data-testid=scene-play]").get_attribute("aria-label") == "Play one turn"
        assert float(slider.input_value()).is_integer()
        assert rest_raf(page, 600) == 0, "frames after stopping the wheel"

        # A canvas scene (another topic) still draws only when its state changes, keeps its backing
        # store across redraws (I19) and moves through fractional values while playing (I17).
        open_lesson(page, origin, "parabola")
        canvas = page.locator("[data-testid=scene-canvas]")
        assert canvas.evaluate("e => e.tagName.toLowerCase()") == "canvas"
        wait_settled(page)
        rest = rest_frames(page)
        assert rest == {"raf": 0, "draws": 0}, f"frames at rest: {rest}"
        resizes = canvas.get_attribute("data-resizes")
        slider = page.locator("[data-testid=scene-slider]")
        slider.focus()
        page.keyboard.press("ArrowRight")
        assert canvas.get_attribute("data-resizes") == resizes, "a redraw resized the canvas"
        moving = page.evaluate(
            """() => new Promise(resolve => {
              const c = document.querySelector('[data-testid=scene-canvas]');
              document.querySelector('[data-testid=scene-play]').click();
              const out = []; const t0 = performance.now();
              const tick = () => { out.push(Number(c.dataset.value));
                if (performance.now() - t0 < 700) requestAnimationFrame(tick); else resolve(out); };
              requestAnimationFrame(tick);
            })"""
        )
        page.locator("[data-testid=scene-play]").click()
        fractional = [v for v in moving if abs(v - round(v)) > 0.01]
        assert len(fractional) >= len(moving) // 3, f"whole-step canvas only: {moving[:8]}"
        wait_settled(page)
        rest = rest_frames(page, 600)
        assert rest == {"raf": 0, "draws": 0}, f"frames after pause: {rest}"

        # A size change resizes the canvas once more.
        page.set_viewport_size({"width": 1280, "height": 720})
        page.wait_for_function("r => document.querySelector('[data-testid=scene-canvas]').dataset.resizes !== r", arg=resizes)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_data_table_follows_state(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1280, 720), route="lesson")
    try:
        page.wait_for_selector("[data-testid=scene-canvas]:is([data-draws], svg)")
        toggle = page.locator("[data-testid=scene-table-toggle]")
        toggle.focus()
        page.keyboard.press("Enter")
        assert toggle.get_attribute("aria-expanded") == "true"
        assert toggle.get_attribute("aria-controls")
        table = page.locator(SCENE_TABLE)
        table.wait_for()
        assert table.locator("caption").inner_text().strip() == "The unit circle · values"
        assert [th.inner_text().strip() for th in table.locator("thead th").all()] == ["θ (°)", "cos θ", "sin θ"]
        current = table.locator("tr[aria-current=true]")
        assert current.locator("th").inner_text().strip() == "55"
        assert current.locator("td").last.inner_text().strip() == "0.819"
        # The same state as the slider: a keyboard step moves the current row.
        page.locator("[data-testid=scene-slider]").focus()
        page.keyboard.press("ArrowRight")
        assert current.locator("th").inner_text().strip() == "56"
        page.locator("[data-testid=scene-slider]").fill("270")
        assert current.locator("th").inner_text().strip() == "270"
        assert current.locator("td").last.inner_text().strip() == "−1"
        assert table.locator("tbody tr").count() == 14
        # The table region is reachable by keyboard.
        region = page.locator("[data-testid=data-table]")
        assert region.get_attribute("tabindex") == "0"
        toggle.focus()
        page.keyboard.press("Shift+Tab")
        page.keyboard.press("Tab")
        for _ in range(8):
            page.keyboard.press("Tab")
            if active(page)["testid"] == "data-table":
                break
        assert active(page)["testid"] == "data-table", active(page)
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- answers and feedback (C4, E8)


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_answer_feedback_by_keyboard(launch, origin, shots, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="lesson")
    try:
        page.wait_for_selector("[data-testid=scene-canvas]:is([data-draws], svg)")
        feedback = page.locator("[data-testid=feedback]")
        verdict = page.locator("[data-testid=verdict]")
        assert verdict.get_attribute("role") == "status", "feedback live region must be mounted before answering"
        assert verdict.get_attribute("aria-live") == "polite"
        assert feedback.locator("[data-testid=verdict]").count() == 1, "the verdict lives in the region the answers point to"
        # Stage 02: the sine pack's choice task (the sign at 210°) comes third; the first two
        # are answered through their own controls.
        tasks = pack("sine")["tasks"]
        open_lesson(page, origin, "sine")
        for i in range(2):
            enter(page, "sine", tasks[i]["answer"], right_value(tasks[i]["answer"]))
            page.locator("[data-testid=feedback-correct]").wait_for()
            page.locator("[data-testid=next-task]").click()
            page.wait_for_function("id => document.querySelector('[data-testid=question]').dataset.task === id", arg=tasks[i + 1]["id"])
            # The Next button is gone: focus moves to the new prompt, so it is read (review 02, UX 5).
            page.wait_for_function("() => document.activeElement?.classList.contains('prompt')")
            assert active(page)["text"] == tasks[i + 1]["prompt"], active(page)
        task = tasks[2]
        options = task["answer"]["options"]
        chips = page.locator("[data-testid=choice]")

        def attempts() -> int:
            """Answers graded for this task, as the Attempts sheet lists them."""
            page.locator("[data-testid=open-attempts]").click()
            page.get_by_role("dialog", name="Attempts").wait_for(state="visible")
            n = page.locator("[data-testid=attempts] li").count()
            page.keyboard.press("Escape")
            page.get_by_role("dialog", name="Attempts").wait_for(state="hidden")
            return n

        assert [c.inner_text().strip() for c in chips.all()] == [o["text"] for o in options]
        keys = [o["key"] for o in options]
        wrong_i = keys.index(task["misconceptions"][0]["answers"][0])
        right_i = keys.index(task["answer"]["correct"])
        other_i = next(i for i in range(len(keys)) if i not in (wrong_i, right_i))

        # Hint is a quiet button in the progress row, not another chip (D30).
        hint = page.get_by_role("button", name="Hint")
        assert hint.evaluate("e => getComputedStyle(e).borderTopColor") in ("rgba(0, 0, 0, 0)", "transparent")
        assert hint.evaluate("e => !e.closest('[data-testid=choices]')")

        # A choice only selects; Check sends it (the answer row of the prototype). Check is off
        # until something is chosen.
        check = page.locator("[data-testid=check]")
        assert check.get_attribute("aria-disabled") == "true"
        assert chips.nth(wrong_i).get_attribute("aria-pressed") == "false"

        # Wrong answer by keyboard: select the chip, then Check. Cross glyph and one line that
        # says why with the pack's repair of this mistake; focus stays on the control used (I1).
        assert page.locator("[data-testid=hint-button]").count() == 1
        chips.nth(wrong_i).focus()
        page.keyboard.press("Enter")
        assert chips.nth(wrong_i).get_attribute("aria-pressed") == "true"
        assert page.locator("[data-testid=feedback-wrong]").count() == 0, "a choice alone sends nothing"
        check.focus()
        page.keyboard.press("Enter")
        wrong = page.locator("[data-testid=feedback-wrong]")
        wrong.wait_for()
        text = " ".join(wrong.inner_text().split())
        said = f"Not correct. {task['misconceptions'][0]['repair']}"
        assert text == said, text
        question_text = " ".join(page.locator("[data-testid=question]").inner_text().split())
        for repair in [m["repair"] for m in task["misconceptions"][1:] if m["repair"] != task["misconceptions"][0]["repair"]]:
            assert repair not in question_text, "only the repair of the mistake made"
        assert page.locator("[data-testid=verdict] [data-testid=repair]").count() == 1
        for old in ("That value does not fit", "That is not it", "in the scene, then try again", "in position"):
            assert old not in question_text, old
        assert chips.nth(wrong_i).locator("svg").count() == 1
        assert "incorrect" in chips.nth(wrong_i).inner_text()
        assert active(page)["testid"] == "check", active(page)
        assert chips.nth(wrong_i).get_attribute("aria-describedby") == feedback.get_attribute("id")
        if browser_name == "chromium":
            shot(page, shots / "lesson/feedback-wrong.png", guard)

        # The same unchanged answer is not graded twice (D-71): one attempt in the list.
        assert attempts() == 1
        check.focus()
        page.keyboard.press("Enter")
        page.locator("[data-testid=verdict-unchanged]").wait_for()
        assert page.locator("[data-testid=verdict-unchanged]").inner_text().strip() == "Already checked. Revise your answer to try again."
        assert " ".join(page.locator("[data-testid=feedback-wrong]").inner_text().split()) == said
        assert attempts() == 1
        check.focus()

        # Shift+Tab reaches the choices (not the page); Tab comes back to Check.
        page.keyboard.press("Shift+Tab")
        assert active(page)["testid"] == "choice"
        page.keyboard.press("Tab")
        assert active(page)["testid"] == "check"

        hint.click()
        level = page.locator("[data-testid=hint-level]").first
        level.wait_for()
        assert task["hint"] in level.inner_text()
        assert level.get_attribute("data-level") in ("attention", "principle", "example")

        # Correct answer: check glyph, full opacity (I6), focus kept on Check, the others settle.
        chips.nth(right_i).focus()
        page.keyboard.press("Enter")
        check.focus()
        page.keyboard.press("Enter")
        page.locator("[data-testid=feedback-correct]").wait_for()
        assert active(page)["testid"] == "check", active(page)
        opacity = chips.nth(right_i).evaluate(
            "e => { let o = 1; for (let n = e; n; n = n.parentElement) o *= Number(getComputedStyle(n).opacity); return o }"
        )
        assert opacity == 1, opacity
        assert chips.nth(wrong_i).get_attribute("aria-disabled") == "true"
        assert check.get_attribute("aria-disabled") == "true"
        assert page.get_by_role("button", name="Hint").count() == 0
        chips.nth(other_i).focus()
        page.keyboard.press("Enter")
        check.focus()
        page.keyboard.press("Enter")
        page.wait_for_timeout(300)
        assert page.locator("[data-testid=feedback-wrong]").count() == 0, "a settled chip and Check send nothing"
        assert attempts() == 2
        assert page.locator("[data-testid=next-task]").inner_text().strip() == f"Next task: {tasks[3]['title']}"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- why an answer is wrong


def verdict_line(page) -> str:
    return " ".join(page.locator("[data-testid=verdict]").inner_text().split())


def answer_wrong(page) -> str:
    """A known mistake of the task on screen; returns the pack's English repair of it."""
    shown = page.locator("[data-testid=question]").get_attribute("data-task")
    task = next(t for t in pack("sine")["tasks"] if t["id"] == shown)
    wrong, repair = wrong_value(task)
    enter(page, "sine", task["answer"], wrong)
    page.locator("[data-testid=feedback-wrong]").wait_for()
    return repair


@pytest.mark.parametrize("browser_name", per_browser("chromium"))
@pytest.mark.parametrize("lang,tag,neutral", [("ru", "ru-RU", "Неверно."), ("de", "de-DE", "Nicht richtig.")])
def test_the_reason_speaks_the_interface_language_and_stays_after_a_reload(launch, origin, browser_name, lang, tag, neutral):
    speak = f"Object.defineProperty(navigator,'languages',{{get:()=>['{tag}']}});Object.defineProperty(navigator,'language',{{get:()=>'{tag}'}})"
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(360, 800), route="lesson&thread=t-sine", init_script=speak)
    try:
        open_lesson(page, origin, "sine")
        english = answer_wrong(page)
        reason = page.locator("[data-testid=verdict] [data-testid=repair]").inner_text().strip()
        assert reason != english and reason in (READY / f"ready.{lang}.ts").read_text(), reason
        assert verdict_line(page) == f"{neutral} {reason}"
        assert horizontal_overflow(page) == []
        reload(page)
        open_lesson(page, origin, "sine")
        page.locator("[data-testid=feedback-wrong]").wait_for()
        assert verdict_line(page) == f"{neutral} {reason}"
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", per_browser("chromium"))
def test_solo_gives_no_reason(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, route="lesson&thread=t-sine")
    try:
        open_lesson(page, origin, "sine")
        page.locator("[data-testid=composer-mode]").click()
        page.get_by_role("menuitemradio", name="Solo").click()
        page.get_by_role("button", name="Hint").wait_for(state="detached")
        repair = answer_wrong(page)
        assert verdict_line(page) == "Not correct."
        assert page.locator("[data-testid=repair]").count() == 0
        assert repair not in page.locator("[data-testid=question]").inner_text()
        reload(page)
        open_lesson(page, origin, "sine")
        page.locator("[data-testid=feedback-wrong]").wait_for()
        assert verdict_line(page) == "Not correct."
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- send and the local tutor (C6, stage 05)


@pytest.mark.parametrize("browser_name,viewport", per_browser(*BROWSERS, viewports=[(1440, 900), (393, 873)]))
def test_send_and_local_tutor(launch, origin, shots, browser_name, viewport):
    # The web demo has the local tutor only: nothing leaves the page; the validated reply of the
    # local tutor shows at once, without a dialog, and is stored with the thread.
    phone = viewport[0] < 800
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=viewport, route="lesson", touch=phone)
    try:
        page.wait_for_selector("[data-testid=scene-canvas]:is([data-draws], svg)")
        box = page.locator("[data-testid=composer-input]")
        question = "What is the height at 90°?"
        box.fill(question)
        box.press("Enter")
        sent = page.locator("[data-testid=sent-message]")
        assert sent.last.inner_text().strip() == question
        reply = page.locator("[data-testid=tutor-reply]")
        reply.first.wait_for(timeout=5000)
        assert reply.count() == 1
        assert reply.get_attribute("data-source") == "offline"
        assert reply.get_attribute("data-state") == "done", reply.get_attribute("data-code")
        assert reply.get_attribute("data-code") is None
        text = reply.locator("[data-testid=reply-text]").inner_text().strip()
        assert text and "90°" in text, text
        assert reply.locator("[data-testid=reply-source]").inner_text() == "Offline tutor"
        assert reply.locator("[data-testid=message-info]").count() == 0, "no Info for the offline tutor"
        assert page.get_by_role("dialog").count() == 0, "sending asks nothing in the web demo"
        assert page.locator("[data-testid=pending-row]").count() == 0
        assert box.input_value() == ""
        assert active(page)["testid"] == "composer-input", f"focus after the reply: {active(page)}"
        assert page.locator("[data-testid=tutor-status]").inner_text() == "Web demo · the offline tutor answers in your browser"
        if browser_name == "chromium":
            shot(page, shots / f"lesson/reply-{viewport[0]}.png", guard)

        # A quick offline question continues the conversation; the old hint skill control is gone.
        chip = page.locator("[data-testid=offline-chip]").first
        chip.click()
        page.locator("[data-testid=tutor-reply]").nth(1).wait_for(timeout=5000)
        assert page.locator("[data-testid=tutor-reply]").nth(1).get_attribute("data-source") == "offline"
        assert page.locator("[data-testid=tutor-reply]").nth(1).get_attribute("data-state") == "done"
        assert page.locator("[data-testid=tutor-reply]").nth(1).locator("[data-testid=reply-text]").inner_text().strip()

        # The conversation is stored with the thread: a reload shows it again.
        page.reload()
        page.wait_for_selector("[data-testid=scene-canvas]:is([data-draws], svg)")
        page.locator("[data-testid=tutor-reply]").nth(1).wait_for(timeout=5000)
        assert page.locator("[data-testid=sent-message]").first.inner_text().strip() == question
        assert page.locator("[data-testid=tutor-reply]").count() == 2
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_composer_pills_and_attachments(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(393, 873), route="lesson", touch=True)
    try:
        page.wait_for_selector("[data-testid=scene-canvas]:is([data-draws], svg)")
        # D-56: labelled pills with chevrons; the default mode is Explain and the web build has no model pill.
        mode = page.locator("[data-testid=composer-mode]")
        assert page.get_by_role("button", name="How the tutor answers: Explain").count() == 1
        assert mode.get_attribute("aria-haspopup") == "menu"
        assert page.locator("[data-testid=composer-model]").count() == 0
        assert page.locator("[data-testid=composer-tutor]").count() == 0
        assert page.locator("[data-testid=composer-add]").get_attribute("aria-label") == "Add to message"
        for pill, icons in (("composer-add", 2), ("composer-mode", 1)):
            loc = page.locator(f"[data-testid={pill}]")
            assert loc.locator("svg").count() >= icons, f"{pill}: expected {icons} icons (chevron included)"
            assert loc.evaluate("e => getComputedStyle(e).borderTopStyle") == "solid"

        # Keyboard: open on the checked item, move, choose; focus returns to the pill.
        mode.focus()
        page.keyboard.press("Enter")
        menu = page.get_by_role("menu", name="How the tutor answers")
        menu.wait_for()
        assert active(page)["role"] == "menuitemradio" and active(page)["text"].startswith("Explain")
        page.keyboard.press("ArrowDown")
        page.keyboard.press("Enter")
        assert menu.count() == 0
        assert active(page)["testid"] == "composer-mode"
        assert page.get_by_role("button", name="How the tutor answers: Guided").count() == 1
        # In Solo the tutor and hints are off: no Hint button and no offline chips.
        mode.click()
        page.get_by_role("menuitemradio", name="Solo").click()
        assert page.get_by_role("button", name="How the tutor answers: Solo").count() == 1
        page.wait_for_function("() => !document.querySelector('[data-testid=offline-chips]')")
        assert page.get_by_role("button", name="Hint").count() == 0
        assert page.locator("[data-testid=offline-chips]").count() == 0, "no offline tutor chips in Solo"
        mode.press("Enter")
        box = page.get_by_role("menu").bounding_box()
        assert box["x"] >= 0 and box["x"] + box["width"] <= 393, f"menu off screen: {box}"
        page.keyboard.press("Escape")
        assert page.get_by_role("menu").count() == 0 and active(page)["testid"] == "composer-mode"

        # Attach the scene values from the toolbar.
        page.locator("[data-testid=scene-attach]").click()
        att = page.locator("[data-testid=composer-attachment]")
        # WebKit gives no innerText while the row is still opening.
        page.wait_for_function(ATTACHMENT_OPEN)
        assert SINE_ATTACHMENT in att.inner_text()
        assert active(page)["testid"] == "composer-input"
        att.get_by_role("button", name="Remove attachment").click()
        assert att.count() == 0

        # Session notes: saved notes attach at once (stage 02: the seeded sine note is real).
        page.locator("[data-testid=composer-add]").click()
        page.get_by_role("menuitem", name="Session notes").click()
        page.wait_for_function(ATTACHMENT_OPEN)
        assert SEED_NOTES["sine"] in att.inner_text()
        assert active(page)["testid"] == "composer-input"
        att.get_by_role("button", name="Remove attachment").click()
        # Empty notes open the Notes panel first (slope has none). The panel is an aside, not a dialog.
        open_lesson(page, origin, "slope")
        page.locator("[data-testid=composer-add]").click()
        page.get_by_role("menuitem", name="Session notes").click()
        notes = page.locator("[data-testid=notes-panel]")
        page.wait_for_function("() => document.querySelector('[data-testid=notes-panel]')?.dataset.state === 'open'")
        assert notes.get_attribute("aria-hidden") == "false" and notes.evaluate("e => e.inert") is False
        page.locator("[data-testid=notes-input]").fill("Height is the sine.")
        notes.get_by_role("button", name="Attach to message").click()
        page.wait_for_function("() => document.querySelector('[data-testid=notes-panel]')?.dataset.state === 'closed'")
        page.wait_for_function(ATTACHMENT_OPEN)
        assert "Height is the sine." in att.inner_text()
        wait_settled(page)
        assert active(page)["testid"] == "composer-input", f"focus after attaching notes: {active(page)}"
        page.locator("[data-testid=open-notes]").click()
        page.wait_for_function("() => document.querySelector('[data-testid=notes-panel]')?.dataset.state === 'open'")
        assert page.locator("[data-testid=notes-input]").input_value() == "Height is the sine.", "attached notes are saved"
        page.keyboard.press("Escape")
        page.wait_for_function("() => document.querySelector('[data-testid=notes-panel]')?.dataset.state === 'closed'")
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- the prototype's lesson layout


CUES = {
    "t-sine": "Drag the point. Its height travels across to the wave.",
    "t-parabola": "Slide h and watch the lowest point of y = (x − h)².",
    "t-slope": "Move m and watch the height of the line at x = 2.",
    "t-harmonic": "Move through a cycle. The height of the point is the displacement.",
    "t-ohm": "Adjust the voltage across a fixed 4 Ω resistor.",
    "t-binary-search": "Change the number of halving steps and watch how many of the 64 items remain.",
    "t-powers-of-two": "Change the number of bits and watch the number of combinations.",
}


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_cue_progress_row_and_expanding_the_scene(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="lesson", init_script=RAF_COUNTER)
    try:
        page.wait_for_selector("[data-testid=scene-canvas]:is([data-draws], svg)")
        wait_settled(page)
        # The model leads the lesson (D-119); what to do with it is said in the tutor's
        # introduction under it, before the task, in every topic.
        scene = rect(page, "[data-testid=scene-card]")
        asked = rect(page, "[data-testid=learner-message]")
        intro = rect(page, "[data-testid=tutor-intro]")
        cue = rect(page, "[data-testid=scene-cue]")
        question = rect(page, "[data-testid=question]")
        assert scene["b"] <= asked["y"] + 1, (scene, asked)
        assert intro["y"] <= cue["y"] and cue["b"] <= intro["b"] + 1, (cue, intro)
        assert scene["b"] <= cue["y"] + 1 and cue["b"] <= question["y"] + 1, (scene, cue, question)
        for thread, text in CUES.items():
            lesson(page, thread, origin)
            assert page.locator("[data-testid=scene-cue]").inner_text().strip() == text, thread

        # The progress row: segments, "Task n of m", the phase. Hint and its price sit under the prompt.
        lesson(page, "t-sine", origin)
        row = page.locator("[data-testid=question] .progress")
        assert page.locator("[data-testid=task-position]").inner_text().strip() == "Task 1 of 6"
        assert page.locator("[data-testid=task-phase]").inner_text().strip() == "Predict first"
        assert row.locator(".marks i").count() == 6 and row.locator(".marks i.current").count() == 1
        hint = rect(page, "[data-testid=hint-button]")
        prompt = rect(page, "[data-testid=question] .prompt")
        assert hint["y"] >= prompt["y"] + prompt["h"] - 1, (hint, prompt)
        price = page.locator("[data-testid=hint-price]")
        assert price.inner_text().strip() == "Any hint marks this task as solved with help."
        assert page.locator("[data-testid=hint-button]").get_attribute("aria-describedby") == price.get_attribute("id")

        # The wheel expands in place and back; it holds still at rest.
        canvas = page.locator("[data-testid=scene-canvas]")
        assert canvas.evaluate("e => e.tagName.toLowerCase()") == "svg"
        h0 = rect(page, "[data-testid=scene-canvas]")["h"]
        page.get_by_role("button", name="Expand lab").click()
        page.get_by_role("button", name="Close lab").wait_for()
        wait_settled(page)
        h1 = rect(page, "[data-testid=scene-canvas]")["h"]
        assert h1 > h0 + 40, (h0, h1)
        assert readout(page) == SINE_READOUT
        assert rest_raf(page, 600) == 0, "frames at rest after expanding"
        page.get_by_role("button", name="Close lab").click()
        page.get_by_role("button", name="Expand lab").wait_for()
        wait_settled(page)
        assert abs(rect(page, "[data-testid=scene-canvas]")["h"] - h0) < 1
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- seven topics (C7)


@pytest.mark.parametrize("browser_name,viewport", per_browser(*BROWSERS, viewports=[(1440, 900), (393, 873)]))
def test_seven_topics(launch, origin, shots, browser_name, viewport):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=viewport, route="lesson", touch=viewport[0] < 800)
    try:
        for thread, (title, want, n) in TOPICS.items():
            lesson(page, thread, origin)
            assert page.locator("h1[data-page-heading]").inner_text().strip() == title
            assert readout(page) == want, f"{thread}: {readout(page)!r}"
            # The answer controls of the task the core opened (stage 02: from the pack).
            task_ids = [t["id"] for t in pack(thread[2:])["tasks"]]
            assert page.locator("[data-testid=question]").get_attribute("data-task") in task_ids
            assert page.locator("[data-testid=answers]").count() == 1
            painted = page.evaluate(
                """() => { const c = document.querySelector('[data-testid=scene-canvas]');
                  if (c.tagName.toLowerCase() === 'svg') {
                    const r = c.getBoundingClientRect();
                    return r.width > 50 && r.height > 50 && c.querySelectorAll('path, circle, rect, line, ellipse').length > 20 ? 1 : 0;
                  }
                  const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0;
                  for (let i = 3; i < d.length; i += 4) if (d[i] > 0) n++; return n / (c.width * c.height) }"""
            )
            assert painted > 0.02, f"{thread}: scene looks blank ({painted:.3f})"
            # D35: typographic minus everywhere in the readout and the table.
            page.locator("[data-testid=scene-table-toggle]").click()
            cells = page.locator(SCENE_TABLE).inner_text()
            assert not any(ch == "-" for ch in cells + readout(page)), f"{thread}: ASCII hyphen as minus"
            page.locator("[data-testid=scene-table-toggle]").click()
            if browser_name == "chromium":
                shot(page, shots / f"lesson/topic-{viewport[0]}-{thread}.png", guard)
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- D1 core sample contract


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_core_sample_and_title(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1280, 720), route="lesson")
    try:
        page.wait_for_selector("[data-testid=sample-status][data-state=ready]")
        value = page.locator("[data-testid=sample-value]")
        assert value.inner_text().strip() == "0.8192" and value.is_visible()
        assert value.get_attribute("data-source") == "wasm"
        assert page.locator("[data-testid=sample-angle]").get_attribute("data-angle") == "55"
        assert page.locator("[data-testid=sample-status] [role=status]").count() == 1
        page.wait_for_function("() => document.title === 'Crastum · sin 55° = 0.8192'")
        assert "wasm" not in page.title().lower() and "native" not in page.title().lower(), page.title()
        page.locator("[data-testid=sidebar] [data-topic=ohm] [data-testid=builtin-open]").click()
        page.wait_for_function("() => document.title === 'Ohm’s law · Crastum'")
        assert page.locator("[data-testid=sample-status]").count() == 0
        page.locator("[data-testid=sidebar] [data-topic=sine] [data-testid=builtin-open]").click()
        page.wait_for_function("() => document.title === 'Crastum · sin 55° = 0.8192'")
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- touch targets in every state (E3)


@pytest.mark.parametrize("browser_name", per_browser("chromium", "webkit"))
def test_lesson_touch_targets(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(393, 873), route="lesson", touch=True)
    small_js = """() => [...document.querySelectorAll(
        'button, a[href], [role=tab], [role=switch], [role=radio], [role^=menuitem], input, select, textarea, summary')]
      .filter(e => { const r = e.getBoundingClientRect(); const s = getComputedStyle(e);
        return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && !e.closest('[inert]')
          && !e.closest('[data-hit-exempt]') && e.type !== 'range' && (r.width < 43.5 || r.height < 43.5) })
      .slice(0, 6).map(e => `${e.tagName.toLowerCase()} "${(e.innerText || e.getAttribute('aria-label') || '').trim().slice(0, 30)}" ${Math.round(e.getBoundingClientRect().width)}x${Math.round(e.getBoundingClientRect().height)}`)"""
    try:
        page.wait_for_selector("[data-testid=scene-canvas]:is([data-draws], svg)")
        page.locator("[data-testid=scene-table-toggle]").click()
        page.locator("[data-testid=check]").click()  # the scene at 55°: a wrong answer
        page.locator("[data-testid=feedback-wrong]").wait_for()
        page.locator("[data-testid=scene-attach]").click()
        assert page.evaluate(small_js) == []
        page.locator("[data-testid=composer-mode]").click()
        assert page.evaluate(small_js) == []
        page.keyboard.press("Escape")
        box = page.locator("[data-testid=composer-input]")
        box.fill("Why 90°?")
        page.locator("[data-testid=composer-send]").click()
        page.locator("[data-testid=tutor-reply]").wait_for(timeout=5000)
        assert page.evaluate(small_js) == []
        assert page.locator("kbd:visible").count() == 0
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- the tutor follows the mode (review)


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_tutor_follows_the_mode(launch, origin, browser_name):
    # The core builds the tutor's context from the stored session: in Solo the tutor is off and
    # says so with its reason; back in Guided it answers again.
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=(1440, 900), route="lesson")
    try:
        page.wait_for_selector("[data-testid=scene-canvas]:is([data-draws], svg)")
        box = page.locator("[data-testid=composer-input]")
        page.locator("[data-testid=composer-mode]").click()
        page.get_by_role("menuitemradio", name="Solo").click()
        page.wait_for_function("() => !document.querySelector('[data-testid=offline-chips]')")
        box.fill("What is the height at 90°?")
        box.press("Enter")
        reply = page.locator("[data-testid=tutor-reply]").last
        reply.wait_for(timeout=5000)
        assert reply.get_attribute("data-state") == "failed"
        assert reply.get_attribute("data-code") == "blocked_mode_tutor", reply.get_attribute("data-code")
        error = reply.locator("[data-testid=chat-error][data-code=blocked_mode_tutor]")
        assert "The tutor is off in this mode. Answer the task to check it." in error.inner_text()
        assert box.input_value() == ""

        page.locator("[data-testid=composer-mode]").click()
        page.get_by_role("menuitemradio", name="Guided").click()
        page.locator("[data-testid=offline-chips]").wait_for()
        box.fill("And at 180°?")
        box.press("Enter")
        page.locator("[data-testid=tutor-reply]").nth(1).wait_for(timeout=5000)
        assert page.locator("[data-testid=tutor-reply]").last.get_attribute("data-state") == "done"
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- axe with open layers (E2)


@pytest.mark.xdist_group("chromium")
@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("viewport", [(360, 800), (1440, 900)], ids=["360", "1440"])
def test_axe_lesson_states(launch, origin, theme, viewport):
    ctx, page, guard = open_app(launch("chromium"), origin, viewport=viewport, theme=theme, route="lesson", bypass_csp=True)

    def check(name):
        wait_settled(page)
        v = run_axe(page)
        assert not v, f"[{name}] " + "\n".join(f"{x['id']}: {x['help']} {x['nodes']}" for x in v)

    try:
        page.wait_for_selector("[data-testid=sample-status][data-state=ready]")
        check("opened")
        page.locator("[data-testid=scene-table-toggle]").click()
        page.locator("[data-testid=check]").click()  # the scene at 55°: a wrong answer
        page.locator("[data-testid=feedback-wrong]").wait_for()
        page.get_by_role("button", name="Hint").click()
        check("table, wrong answer, hint")
        page.locator("[data-testid=composer-mode]").click()
        check("mode menu")
        page.keyboard.press("Escape")
        page.locator("[data-testid=composer-input]").fill("Why 90°?")
        page.locator("[data-testid=composer-input]").press("Enter")
        page.locator("[data-testid=tutor-reply]").wait_for(timeout=5000)
        check("offline tutor reply")
        # The notes panel is non-modal: it opens as an aside, closes on Escape; Attempts is a sheet.
        page.locator("[data-testid=open-notes]").click()
        page.wait_for_function("() => document.querySelector('[data-testid=notes-panel]')?.dataset.state === 'open'")
        check("Notes panel")
        page.keyboard.press("Escape")
        page.wait_for_function("() => document.querySelector('[data-testid=notes-panel]')?.dataset.state === 'closed'")
        page.locator("[data-testid=open-attempts]").click()
        page.get_by_role("dialog", name="Attempts").wait_for(state="visible")
        check("Attempts sheet")
        page.keyboard.press("Escape")
        page.get_by_role("dialog", name="Attempts").wait_for(state="hidden")
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- help ladder (WP-05 steps 2 and 3)

LEVEL_LABELS = {"attention": "Where to look", "principle": "Rule to use", "example": "Different example"}


@pytest.mark.parametrize("browser_name,viewport", per_browser(*BROWSERS, viewports=[(1280, 800), (393, 873)]))
def test_help_ladder_price_position_and_solution(launch, origin, shots, browser_name, viewport):
    ctx, page, guard = open_app(launch(browser_name), origin, viewport=viewport, route="lesson&thread=t-slope", touch=viewport[0] < 800, seeded=False)
    try:
        open_lesson(page, origin, "slope")
        button = page.locator("[data-testid=hint-button]")
        # Before any help: "Hint" with its price; the price is the button's description.
        assert button.inner_text().strip() == "Hint"
        price = page.locator("[data-testid=hint-price]")
        assert price.inner_text().strip() == "Any hint marks this task as solved with help."
        assert button.get_attribute("aria-describedby") == price.get_attribute("id")
        assert horizontal_overflow(page) == []

        # A wrong answer says why, and the answer stays editable.
        task = next(t for t in pack("slope")["tasks"] if t["id"] == page.locator("[data-testid=question]").get_attribute("data-task"))
        wrong, repair = wrong_value(task)
        enter(page, "slope", task["answer"], wrong)
        page.locator("[data-testid=feedback-wrong]").wait_for()
        assert " ".join(page.locator("[data-testid=verdict]").inner_text().split()) == f"Not correct. {repair}"
        assert page.locator("[data-testid=answer-input]").is_editable()

        # Hints: each level appears with its label, and the price is gone after the first.
        shown = 0
        while button.get_attribute("data-next") != "worked_example":
            button.click()
            shown += 1
            page.wait_for_function("n => document.querySelectorAll('[data-testid=hint-level]').length === n", arg=shown)
            level = page.locator("[data-testid=hint-level]").nth(shown - 1)
            assert level.locator(".label").inner_text().strip() == LEVEL_LABELS[level.get_attribute("data-level")]
            assert page.evaluate("document.activeElement.dataset.testid") == "hint-level", "focus moves to the new level"
            assert page.locator("[data-testid=hint-price]").count() == 0
            if button.get_attribute("data-next") != "worked_example":
                assert button.inner_text().strip() == "Next hint"
        # The reason stays in the verdict, once, and no level of help repeats it.
        assert shown >= 1 and page.locator("[data-testid=question]").inner_text().count(repair) == 1
        assert all(repair not in text for text in page.locator("[data-testid=hint-level]").all_inner_texts())
        assert button.inner_text().strip() == "Show solution"
        if browser_name == "chromium":
            shot(page, shots / f"lesson/help-{viewport[0]}.png", guard)
            page.locator("[data-testid=question]").screenshot(path=str(shots / f"lesson/help-card-{viewport[0]}.png"))

        # Reload keeps every shown level, oldest first.
        reload(page)
        open_lesson(page, origin, "slope")
        assert page.locator("[data-testid=hint-level]").count() == shown
        assert button.inner_text().strip() == "Show solution"

        # Show solution asks first: "This counts as help." with two buttons; nothing is shown yet.
        button.click()
        offer = page.locator("[data-testid=solution-offer]")
        offer.wait_for()
        assert offer.inner_text().split() == "This counts as help. Show solution Keep trying".split()
        assert page.evaluate("document.activeElement.dataset.testid") == "solution-offer"
        assert page.locator("[data-testid=hint-level]").count() == shown
        # The offer survives a reload, and "Keep trying" withdraws it.
        reload(page)
        open_lesson(page, origin, "slope")
        offer.wait_for()
        page.locator("[data-testid=solution-decline]").click()
        button.wait_for()
        assert page.locator("[data-testid=solution-offer]").count() == 0
        assert page.locator("[data-testid=hint-level]").count() == shown
        assert page.evaluate("document.activeElement.dataset.testid") == "hint-button"
        assert horizontal_overflow(page) == []

        # Confirm: the solution is shown, the task ends, nothing says "solved".
        button.click()
        offer.wait_for()
        if browser_name == "chromium":
            shot(page, shots / f"lesson/solution-offer-{viewport[0]}.png", guard)
            page.locator("[data-testid=question]").screenshot(path=str(shots / f"lesson/solution-offer-card-{viewport[0]}.png"))
        page.locator("[data-testid=solution-confirm]").click()
        page.locator("[data-testid=feedback-solution]").wait_for()
        verdict = page.locator("[data-testid=verdict]").inner_text().strip()
        assert verdict == "Solution viewed. Try another case with less help.", verdict
        assert "solved" not in verdict.lower()
        last = page.locator("[data-testid=hint-level]").last
        assert last.get_attribute("data-level") == "worked_example"
        assert last.locator(".label").inner_text().strip() == "Solution"
        assert page.locator("[data-testid=hint-level]").count() == shown + 1
        assert page.locator("[data-testid=hint-button]").count() == 0
        assert page.locator("[data-testid=answer-input]").get_attribute("readonly") is not None
        assert page.locator("[data-testid=check]").get_attribute("aria-disabled") == "true"
        assert page.locator("[data-testid=next-task]").count() == 1
        assert horizontal_overflow(page) == []
        if browser_name == "chromium":
            shot(page, shots / f"lesson/solution-viewed-{viewport[0]}.png", guard)
            page.locator("[data-testid=question]").screenshot(path=str(shots / f"lesson/solution-viewed-card-{viewport[0]}.png"))
        reload(page)
        open_lesson(page, origin, "slope")
        assert page.locator("[data-testid=verdict]").inner_text().strip() == "Solution viewed. Try another case with less help."
        assert page.locator("[data-testid=hint-level]").count() == shown + 1
        guard.check()
    finally:
        ctx.close()


# ---------------------------------------------------------------- the unified conversation (session 4)


@pytest.mark.xdist_group("chromium")
def test_offline_chip_reply_actions_and_save_to_notes(launch, origin):
    ctx, page, guard = open_app(launch("chromium"), origin, viewport=(1440, 900), route="lesson")
    try:
        page.wait_for_selector("[data-testid=scene-canvas]")
        chips = page.locator("[data-testid=offline-chip]")
        assert chips.count() >= 1
        chips.first.click()
        reply = page.locator("[data-testid=tutor-reply]").first
        reply.wait_for(timeout=5000)
        page.wait_for_function("() => document.querySelector('[data-testid=tutor-reply]')?.dataset.state === 'done'")
        assert reply.get_attribute("data-source") == "offline"
        assert reply.locator("[data-testid=reply-source]").inner_text() == "Offline tutor"
        text = reply.locator("[data-testid=reply-text]").inner_text().strip()
        assert text
        # Save to notes and Copy, but no Info (there is no model request to describe).
        save = reply.locator("[data-testid=message-save]")
        copy = reply.locator("[data-testid=message-copy]")
        assert save.count() == 1 and save.is_visible()
        assert copy.count() == 1 and copy.is_visible()
        assert reply.locator("[data-testid=message-info]").count() == 0
        save.click()
        page.locator("[data-testid=open-notes]").click()
        page.wait_for_function("() => document.querySelector('[data-testid=notes-panel]')?.dataset.state === 'open'")
        notes = page.locator("[data-testid=notes-input]")
        page.wait_for_function("t => document.querySelector('[data-testid=notes-input]')?.value.includes(t)", arg=text[:40])
        assert text in notes.input_value()
        guard.check()
    finally:
        ctx.close()


@pytest.mark.xdist_group("chromium")
def test_composer_enter_newline_and_growth_limit(launch, origin):
    ctx, page, guard = open_app(launch("chromium"), origin, viewport=(1440, 900), route="lesson", reduced_motion="reduce")
    try:
        page.wait_for_selector("[data-testid=scene-canvas]")
        box = page.locator("[data-testid=composer-input]")
        h0 = box.bounding_box()["height"]
        box.fill("first line")
        box.press("Shift+Enter")
        box.type("second line")
        assert box.input_value() == "first line\nsecond line"
        page.wait_for_function("h => document.querySelector('[data-testid=composer-input]').getBoundingClientRect().height > h + 8", arg=h0)
        h1 = box.bounding_box()["height"]
        assert h1 > h0 + 8, (h0, h1)
        # Shift+Enter added a line and sent nothing.
        assert page.locator("[data-testid=sent-message]").count() == 0
        for i in range(14):
            box.press("Shift+Enter")
            box.type("x")
        page.wait_for_function(
            "() => { const e = document.querySelector('[data-testid=composer-input]');"
            " return e.getBoundingClientRect().height >= parseFloat(getComputedStyle(e).maxHeight) - 0.5 }"
        )
        max_h = box.evaluate("e => parseFloat(getComputedStyle(e).maxHeight)")
        full_h = box.bounding_box()["height"]
        assert abs(full_h - max_h) <= 0.5, (full_h, max_h)
        # More lines do not grow it past its limit.
        box.press("Shift+Enter")
        box.type("y")
        assert abs(box.bounding_box()["height"] - full_h) <= 0.5
        assert box.bounding_box()["height"] <= max_h + 0.5
        # Enter sends the draft and clears the composer.
        box.fill("Sent by Enter")
        box.press("Enter")
        sent = page.locator("[data-testid=sent-message]")
        sent.first.wait_for(timeout=5000)
        assert sent.last.inner_text().strip() == "Sent by Enter"
        assert box.input_value() == ""
        page.locator("[data-testid=tutor-reply]").first.wait_for(timeout=5000)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.xdist_group("chromium")
def test_reduced_motion_has_no_running_transform_animation_after_reply(launch, origin):
    ctx, page, guard = open_app(launch("chromium"), origin, viewport=(1440, 900), route="lesson", reduced_motion="reduce")
    try:
        page.wait_for_selector("[data-testid=scene-canvas]")
        page.locator("[data-testid=offline-chip]").first.click()
        page.locator("[data-testid=tutor-reply]").first.wait_for(timeout=5000)
        page.wait_for_function("() => document.querySelector('[data-testid=tutor-reply]')?.dataset.state === 'done'")
        moving = page.evaluate(
            """() => document.getAnimations().filter(a => a.playState === 'running').map(a => {
              const target = a.effect?.target;
              if (!(target instanceof Element) || !target.closest('[data-testid=lesson]')) return null;
              const props = new Set();
              for (const frame of (a.effect?.getKeyframes?.() ?? []))
                for (const key of Object.keys(frame))
                  if (['transform', 'translate', 'rotate', 'scale'].includes(key) && frame[key] && frame[key] !== 'none')
                    props.add(key);
              return props.size ? { target: target.tagName.toLowerCase() + '.' +
                String(target.className?.baseVal ?? target.className).slice(0, 40), props: [...props] } : null;
            }).filter(Boolean)"""
        )
        assert moving == [], f"running transform animations under reduced motion after a reply: {moving}"
        guard.check()
    finally:
        ctx.close()

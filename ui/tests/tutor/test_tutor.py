"""Stage 05ui behaviour through real controls, three engines.

Web build: the offline tutor answers in the lesson without any consent sheet, and the model
features say in one line that they work in the desktop app.

Desktop bundle on the fixture host (real host commands, disposable store, loopback fixture
model): consent with cancel and approve (the provider receives exactly the text shown),
Stop while streaming, generated lessons made through the host's own draft commands (repair,
save, placement clearing the generated flag), the Models settings with a key that is never
shown again and is forgotten when the endpoint changes, PDF import preview, skill switches
and edited instructions.
"""

from __future__ import annotations

import json
import re
import uuid

import pytest
from conftest import CANARY_KEY, FIXTURES, dump, fake_program, note_planted, open_desktop
from models_support import connected, fill_provider, open_advanced, provider_row, settle
from support import BROWSERS, open_app
from support import goto as load

ALL = [pytest.param(b, id=b, marks=pytest.mark.xdist_group(b)) for b in BROWSERS]
T = 20000  # ms: host and model round trips in slow engines


# ------------------------------------------------------------------ helpers


def goto(page, origin, route=None):
    """A full page load once no host call is in flight (fixture host only; see ipc_shim.js)."""
    page.wait_for_function("() => !(window.__ATLAS_INFLIGHT__ > 0)", timeout=T)
    load(page, origin, route)


def open_thread(page, origin, thread_id):
    """Opens one stored thread by deep link after any host call in flight has settled."""
    page.wait_for_function("() => !(window.__ATLAS_INFLIGHT__ > 0)", timeout=T)
    page.goto(f"{origin}/?route=lesson&thread={thread_id}", wait_until="load")
    page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=T)
    page.wait_for_function(
        "t => document.querySelector('[data-testid=shell]')?.dataset.thread === t", arg=thread_id, timeout=T
    )


def ipc(page, cmd: str, request: dict | None = None):
    args = {} if request is None else {"request": request}
    return page.evaluate("([cmd, args]) => window.__TAURI_INTERNALS__.invoke(cmd, args)", [cmd, args])


def draft_run_ipc(page, request_id: str, digest: str):
    """Runs an approved draft through the host's streaming command and keeps its events."""
    return page.evaluate(
        """async ([request_id, digest]) => {
          const events = []
          const id = window.__TAURI_INTERNALS__.transformCallback((raw) => {
            if (raw && raw.message !== undefined) events.push(raw.message)
          }, false)
          try {
            const summary = await window.__TAURI_INTERNALS__.invoke('draft_run', {
              request: { request_id, digest },
              onEvent: `__CHANNEL__:${id}`,
            })
            return { summary, events }
          } finally {
            window.__TAURI_INTERNALS__.unregisterCallback(id)
          }
        }""",
        [request_id, digest],
    )


def new_draft(page, topic: str):
    """draft_ask: prepares a pack draft on the host and returns its request ID and reply."""
    request_id = f"d-{uuid.uuid4().hex[:12]}"
    ask = ipc(page, "draft_ask", {"request_id": request_id, "topic": topic})
    assert ask["route"] == "consent", ask
    assert ask["preview"]["kind"]["kind"] == "pack_draft", ask["preview"]["kind"]
    return request_id, ask


def save_pack_as_topic(page, summary: dict):
    """generated_save + thread_create + thread_state_save: the steps of DraftSheet's Save."""
    pack = summary["pack"]
    item = ipc(page, "generated_save", {"pack_id": pack["pack_id"]})
    thread_id = f"u-{uuid.uuid4().hex[:12]}"
    ipc(
        page,
        "thread_create",
        {"id": thread_id, "subject": "mine", "title": item["title"], "kind": "own", "topic": None},
    )
    ipc(
        page,
        "thread_state_save",
        {
            "thread_id": thread_id,
            "seq": 1,
            "note": "",
            "draft": "",
            "scene": None,
            "view": {"pack": {"id": item["pack_id"], "rev": item["rev"]}},
        },
    )
    return item, thread_id


def draft_and_save(page, topic: str):
    """One accepted pack draft, saved as a learner's own topic linked to it."""
    request_id, ask = new_draft(page, topic)
    run = draft_run_ipc(page, request_id, ask["preview"]["digest"])
    assert run["summary"]["outcome"] == "accepted", run["summary"]
    item, thread_id = save_pack_as_topic(page, run["summary"])
    return {"request_id": request_id, "ask": ask, "run": run, "item": item, "thread_id": thread_id}


def generated_lesson(page, origin, topic):
    """A stored generated lesson, open at its first task; returns its thread ID."""
    made = draft_and_save(page, topic)
    open_thread(page, origin, made["thread_id"])
    page.locator("[data-testid=generated-lesson]").wait_for(timeout=T)
    page.locator("[data-testid=generated-task][data-mode]").wait_for(timeout=T)
    return made["thread_id"]


def add_provider(
    page,
    model,
    *,
    key: str | None = CANARY_KEY,
    slots=("strong", "cheap"),
    label="Fixture model",
    consent_policy: str | None = None,
):
    """Settings > Models: a custom OpenAI-compatible provider on the fixture model, saved and
    tested with its key, then the slots and, when named, the consent policy."""
    goto(page, page.url.split("?")[0].rstrip("/"), "settings/models")
    fill_provider(page, label=label, endpoint=model.endpoint, key=key)
    row = connected(page, label)
    if key is not None:
        row.locator("[data-testid=provider-key-state][data-has-key=true]").wait_for(timeout=T)
    pid = row.get_attribute("data-id")
    if slots:
        open_advanced(page)
        for s in slots:
            page.locator(f"[data-testid=slot-{s}]").select_option(pid)
            settle(page)
    if consent_policy is not None:
        row.locator("[data-testid=provider-policy]").select_option(consent_policy)
        page.wait_for_function(
            "async ([id, policy]) => (await window.__TAURI_INTERNALS__.invoke('tutor_config_get'))"
            ".providers.some((p) => p.id === id && p.consent_policy === policy)",
            arg=[pid, consent_policy],
            timeout=T,
        )
        settle(page)
    return pid


def open_sine(page):
    goto(page, page.url.split("?")[0].rstrip("/"), "lesson")
    page.wait_for_selector("[data-testid=question][data-task]", timeout=T)


def consent_open(page):
    page.locator("[data-testid=consent-sheet][open]").wait_for(timeout=T)


def tutoring(page):
    """Skills: the Tutoring group (question, hint and others live there)."""
    page.get_by_role("tab", name=re.compile("Tutoring")).first.click()
    page.locator("[data-testid=skill-row][data-skill=question]").wait_for(timeout=T)


def pre_text(page, testid: str) -> str:
    return page.locator(f"[data-testid=consent-sheet][open] [data-testid={testid}]").evaluate("e => e.textContent")


def focused_on(page, js_test: str):
    """Waits until the focused element passes `js_test` (an expression over `a`)."""
    page.wait_for_function(f"() => {{ const a = document.activeElement; return !!a && ({js_test}) }}", timeout=T)


def own_topic(page, origin, topic):
    goto(page, origin, "start")
    page.locator("[data-testid=start-input]").fill(topic)
    page.keyboard.press("Enter")
    page.locator("[data-testid=own-topic]").wait_for(timeout=T)
    return page.locator("[data-testid=shell]").get_attribute("data-thread")


# ------------------------------------------------------------------ web build


@pytest.mark.parametrize("browser_name", ALL)
def test_web_local_tutor_answers_without_consent(launch, web_origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), web_origin, route="lesson")
    page.wait_for_selector("[data-testid=question][data-task]", timeout=T)
    # A quick offline chip is answered by the script on this device, without any consent sheet.
    page.locator("[data-testid=offline-chip]").first.click()
    reply = page.locator("[data-testid=tutor-reply][data-source=offline][data-state=done]").last
    reply.wait_for(timeout=T)
    assert reply.locator("[data-testid=reply-text]").inner_text().strip()
    assert "Offline tutor" in reply.locator("[data-testid=reply-source]").inner_text()
    assert page.locator("[data-testid=consent-sheet][open]").count() == 0
    page.locator("[data-testid=composer-input]").fill("Why is the sine positive here?")
    page.locator("[data-testid=composer-send]").click()
    page.wait_for_function(
        "() => document.querySelectorAll('[data-testid=tutor-reply][data-source=offline][data-state=done]').length >= 2",
        timeout=T,
    )
    assert page.locator("[data-testid=consent-sheet][open]").count() == 0
    last = page.locator("[data-testid=tutor-reply][data-source=offline][data-state=done]").last
    assert "Offline tutor" in last.locator("[data-testid=reply-source]").inner_text()
    goto(page, web_origin, "settings/models")
    assert page.locator("[data-testid=models-web-note]").is_visible()
    assert page.locator("[data-testid=add-preset]").count() == 0
    goto(page, web_origin, "library")
    assert page.locator("[data-testid=library-pdf-note]").is_visible()
    assert page.locator("[data-testid=library-import-pdf]").count() == 0
    guard.check("web local tutor")
    ctx.close()


# ------------------------------------------------------------------ desktop bundle on the fixture host


@pytest.mark.parametrize("browser_name", ALL)
def test_consent_cancel_sends_nothing_and_allow_sends_exactly_the_preview(
    launch, host, model, run_dir, browser_name
):
    ctx, page, guard = open_desktop(launch(browser_name), host)
    note_planted(run_dir, "Models settings (consent test)")
    add_provider(page, model, consent_policy="every")
    open_sine(page)

    question = "Why is the sine positive here?"
    page.locator("[data-testid=composer-input]").fill(question)
    page.locator("[data-testid=composer-send]").click()
    consent_open(page)
    assert page.locator("[data-testid=consent-kind]").get_attribute("data-kind") == "free_chat"
    dest = page.locator("[data-testid=consent-destination]").inner_text()
    assert model.origin.split("//")[1] in dest, dest
    assert page.locator("[data-testid=consent-data-path]").inner_text().strip()
    assert page.locator("[data-testid=consent-limits]").inner_text().strip()
    assert re.search(r"[0-9a-f]{16}", page.locator("[data-testid=consent-digest]").inner_text())
    # The texts scroll inside the sheet: each is a named region the keyboard can reach.
    for testid in ("consent-system", "consent-user"):
        text = page.locator(f"[data-testid={testid}]")
        assert text.get_attribute("tabindex") == "0" and text.get_attribute("role") == "region", testid
        assert text.evaluate("e => document.getElementById(e.getAttribute('aria-labelledby'))?.textContent.trim()"), testid
    page.locator("[data-testid=consent-cancel]").click()
    page.wait_for_function("() => !document.querySelector('[data-testid=consent-sheet][open]')", timeout=T)
    assert model.requests() == [], "a declined request reached the provider"
    assert page.locator("[data-testid=tutor-reply][data-source=model]").count() == 0
    assert page.locator("[data-testid=composer-input]").input_value() == question

    model.script({"text": "Because the point above the axis has a positive height.", "chunks": 4})
    page.locator("[data-testid=composer-send]").click()
    consent_open(page)
    shown_system = pre_text(page, "consent-system")
    shown_user = pre_text(page, "consent-user")
    page.locator("[data-testid=consent-sheet][open] [data-testid=consent-allow]").click()
    done = page.locator("[data-testid=tutor-reply][data-source=model][data-state=done]").last
    done.wait_for(timeout=T)
    assert done.locator("[data-testid=reply-text]").inner_text().strip()
    # The Info popover reports an unknown cost for a custom endpoint, never a guessed price.
    done.locator("[data-testid=message-info]").click()
    info = page.get_by_role("dialog", name="About this answer")
    info.wait_for(timeout=T)
    assert "Not reported" in info.inner_text()
    page.keyboard.press("Escape")
    reqs = model.requests()
    assert len(reqs) == 1
    assert reqs[0]["user"] == shown_user, "the provider got another user text than the consent sheet showed"
    assert reqs[0]["system"] == shown_system, "the provider got another system text than the consent sheet showed"
    assert reqs[0]["auth_ok"], "the key entered in Settings was not used"

    # The meter lists the request; the backup export holds no key (scanned by the gate too).
    goto(page, host.origin, "settings/models")
    open_advanced(page)
    page.locator("[data-testid=meter-row]").first.wait_for(timeout=T)
    assert page.locator("[data-testid=meter-row]").first.get_attribute("data-cost") == "unknown", (
        "a custom endpoint must show an unknown cost"
    )
    assert page.locator("[data-testid=meter-session-total]").is_visible()
    goto(page, host.origin, "settings/data")
    page.locator("[data-testid=backup-export]").click()
    page.wait_for_timeout(1500)
    backup = host.data / "fixture-backup.json"
    assert backup.is_file(), "the backup export was not written"
    assert CANARY_KEY not in backup.read_text()
    assert CANARY_KEY not in page.content()
    dump(page, run_dir, "after-run")
    guard.check("consent")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_cancel_while_streaming_stops_the_reply(launch, host, open_model, run_dir, browser_name):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    model.script(
        {
            "text": "The height of the point is its sine. " * 4,
            "chunks": 60,
            "delay_ms": 200,
        }
    )
    open_sine(page)
    page.locator("[data-testid=composer-input]").fill("Explain the height, please.")
    page.locator("[data-testid=composer-send]").click()
    page.locator("[data-testid=tutor-reply][data-state=streaming]").last.wait_for(timeout=T)
    page.wait_for_function(
        "() => (document.querySelector('[data-testid=tutor-reply][data-state=streaming] [data-testid=reply-text]')?.textContent || '').length > 0",
        timeout=T,
    )
    page.locator("[data-testid=composer-stop]").wait_for(timeout=T)
    page.locator("[data-testid=composer-stop]").click()
    page.locator(
        "[data-testid=tutor-reply][data-state=interrupted], [data-testid=tutor-reply][data-state=failed][data-code=cancelled]"
    ).last.wait_for(timeout=T)
    assert page.locator("[data-testid=tutor-reply][data-source=model][data-state=done]").count() == 0
    dump(page, run_dir, "cancelled")
    guard.check("cancel")
    ctx.close()


def answer_placement(page):
    """Answers every placement item of the fixture pack correctly, matched by prompt."""
    right = {
        "What is 20% of 50?": ("num", "10"),
        "A price rises from 40 to 50. By what percent did it rise?": ("num", "25"),
        "Which is larger: 30% of 60 or 60% of 30?": ("choice", "equal"),
        "Write 15% of x as an expression in x.": ("num", "0.15*x"),
    }
    for _ in range(4):
        form = page.locator("[data-testid=placement]")
        form.wait_for(timeout=T)
        prompt = form.locator("h2").inner_text().strip()
        kind, value = right[prompt]
        if kind == "choice":
            form.locator(f"[data-testid=choice][data-key={value}]").click()
        else:
            form.locator("input").first.fill(value)
        page.locator("[data-testid=placement-next]").click()
        page.wait_for_function(
            "p => { const h = document.querySelector('[data-testid=placement] h2');"
            " return !h || h.textContent.trim() !== p || document.querySelector('[data-testid=placement-result]') }",
            arg=prompt,
            timeout=T,
        )


@pytest.mark.parametrize("browser_name", ALL)
def test_teach_me_x_repairs_saves_and_placement_clears_the_flag(
    launch, host_factory, open_model, run_dir, browser_name
):
    model = open_model
    host = host_factory()
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    model.script({"pack": "invalid-pack.json", "chunks": 8}, {"pack": "valid-pack.json", "chunks": 8})
    request_id, ask = new_draft(page, "Percentages for shopping")
    preview = ask["preview"]
    assert preview["kind"]["max_repairs"] >= 1
    assert "Percentages for shopping" in preview["user"]
    assert model.requests() == [], "a draft request left before its preview was approved"
    run = draft_run_ipc(page, request_id, preview["digest"])
    summary = run["summary"]
    bodies = [e["body"] for e in run["events"]]
    starts = [b["attempt"] for b in bodies if b["kind"] == "attempt_start"]
    assert starts == [1, 2], starts
    ends = {b["attempt"]: b for b in bodies if b["kind"] == "attempt_end"}
    assert ends[1]["valid"] is False
    assert any(p["code"] == "misconception_answer_correct" for p in ends[1]["problems"]), ends[1]["problems"]
    assert ends[2]["valid"] is True
    done_event = [b for b in bodies if b["kind"] == "done"][-1]["outcome"]
    assert done_event["outcome"] == "accepted" and done_event["code"] == "valid"
    assert summary["outcome"] == "accepted" and summary["code"] == "valid"
    assert summary["max_attempts"] == 3, "Draft 2 of 3: two attempts of a three-attempt budget"
    assert [a["attempt"] for a in summary["attempts"]] == [1, 2]
    assert any(p["code"] == "misconception_answer_correct" for p in summary["attempts"][0]["problems"])
    assert summary["attempts"][1]["problems"] == []
    reqs = model.requests()
    assert len(reqs) == 2 and '"repair"' in reqs[1]["user"], "the repair request did not follow the invalid draft"

    item, thread_id = save_pack_as_topic(page, summary)
    open_thread(page, host.origin, thread_id)
    page.locator("[data-testid=generated-lesson]").wait_for(timeout=T)
    assert page.locator("[data-testid=generated-tag]").is_visible()
    page.locator("[data-testid=generated-task][data-mode]").wait_for(timeout=T)

    # A restart of the host keeps the pack and its flag.
    ctx.close()
    host.stop()
    host2 = host_factory()
    ctx, page, guard = open_desktop(launch(browser_name), host2)
    page.locator(f"[data-testid=topic-row][data-topic-id={thread_id}] [data-testid=topic-open]").click()
    page.locator("[data-testid=generated-tag]").wait_for(timeout=T)

    page.locator("[data-testid=placement-start]").click()
    # The start button is gone: focus is on the first question's prompt (E8).
    focused_on(page, "a.tagName === 'H2' && !!a.closest('[data-testid=placement]')")
    answer_placement(page)
    result = page.locator("[data-testid=placement-result]")
    result.wait_for(timeout=T)
    assert result.get_attribute("data-cleared") == "true", result.inner_text()
    focused_on(page, "a.dataset.testid === 'placement-result'")
    assert page.locator("[data-testid=generated-tag]").count() == 0
    dump(page, run_dir, "placement")
    guard.check("teach me x")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_solo_turns_the_tutor_off_in_a_generated_lesson(launch, host, open_model, run_dir, browser_name):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    model.script(
        {"pack": "valid-pack.json", "chunks": 4},
        {"pack": "valid-pack.json", "chunks": 4},
        {"text": "Start with the first task.", "chunks": 3},
    )
    # An accepted draft closed without saving is discarded on the host and leaves no lesson.
    dropped_id, dropped_ask = new_draft(page, "Dropped percentages")
    dropped = draft_run_ipc(page, dropped_id, dropped_ask["preview"]["digest"])
    assert dropped["summary"]["outcome"] == "accepted"
    dropped_pack = dropped["summary"]["pack"]["pack_id"]
    ipc(page, "generated_discard", {"pack_id": dropped_pack})
    assert all(g["pack_id"] != dropped_pack for g in ipc(page, "generated_list"))

    made = draft_and_save(page, "Percentages for shopping")
    open_thread(page, host.origin, made["thread_id"])
    page.locator("[data-testid=generated-lesson]").wait_for(timeout=T)
    task = page.locator("[data-testid=generated-task]")
    # The mode is there once the session is loaded.
    page.locator("[data-testid=generated-task][data-mode=guided]").wait_for(timeout=T)
    assert task.locator("h2").inner_text().strip()
    # Guided: a question in the generated lesson reaches the model with its text and mode.
    page.locator("[data-testid=composer-mode]").click()
    page.get_by_role("menuitemradio", name="Guided").click()
    page.get_by_role("button", name="How the tutor answers: Guided").wait_for(timeout=T)
    assert task.get_attribute("data-mode") == "guided"
    page.locator("[data-testid=composer-input]").fill("Where do I start?")
    page.locator("[data-testid=composer-send]").click()
    reply = page.locator("[data-testid=tutor-reply][data-source=model][data-state=done]").last
    reply.wait_for(timeout=T)
    reqs = model.requests()
    assert len(reqs) == 3, "two draft requests and the guided question"
    assert "Where do I start?" in reqs[-1]["user"]
    assert "Mode: Guided." in reqs[-1]["system"], reqs[-1]["system"]

    # Solo: the task opens again in Solo, the tutor is off and says why; nothing is sent.
    page.locator("[data-testid=composer-mode]").click()
    page.get_by_role("menuitemradio", name="Solo").click()
    page.locator("[data-testid=generated-task][data-mode=solo]").wait_for(timeout=T)
    before = len(model.requests())
    box = page.locator("[data-testid=composer-input]")
    box.fill("What is the answer?")
    box.press("Enter")
    reply = page.locator("[data-testid=tutor-reply][data-code=blocked_mode_tutor]").last
    reply.wait_for(timeout=T)
    assert reply.get_attribute("data-state") == "failed"
    assert "The tutor is off in this mode" in reply.inner_text()
    assert page.locator("[data-testid=consent-sheet][open]").count() == 0
    assert len(model.requests()) == before, "a Solo question reached the model"
    dump(page, run_dir, "generated-solo")
    guard.check("generated solo")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_each_generated_lesson_keeps_its_own_task_and_focus_follows_it(launch, host, open_model, run_dir, browser_name):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    model.script({"pack": "valid-pack.json", "chunks": 4}, {"pack": "valid-pack.json", "chunks": 4})
    first = draft_and_save(page, "Percentages for shopping")["thread_id"]
    second = draft_and_save(page, "Percentages again")["thread_id"]
    assert first and second and first != second
    open_thread(page, host.origin, second)
    page.locator("[data-testid=generated-lesson]").wait_for(timeout=T)

    def switch_to(thread):
        """The other generated lesson through the sidebar: the lesson screen stays mounted."""
        page.locator(f"[data-testid=topic-row][data-topic-id={thread}] [data-testid=topic-open]").click()
        page.wait_for_function(
            "t => document.querySelector('[data-testid=shell]')?.dataset.thread === t", arg=thread, timeout=T
        )

    switch_to(first)
    task = page.locator("[data-testid=generated-task]")
    page.locator("[data-testid=generated-task][data-task=percent-of][data-mode=guided]").wait_for(timeout=T)
    status = page.locator("[data-testid=generated-status]")
    assert status.get_attribute("role") == "status", "the verdict line has no mounted live region"

    # A right answer is announced in the status region; Check is gone, focus is on Next task.
    task.locator("input").first.fill("10")
    page.locator("[data-testid=generated-check]").click()
    status.locator("[data-testid=generated-feedback][data-correct=true]").wait_for(timeout=T)
    focused_on(page, "a.dataset.testid === 'generated-next'")
    page.keyboard.press("Enter")
    page.locator("[data-testid=generated-task][data-task=percent-change][data-mode=guided]").wait_for(timeout=T)
    focused_on(page, "a.tagName === 'H2' && !!a.closest('[data-testid=generated-task]')")
    assert "Task 2 of 4" in task.inner_text()
    assert status.locator("[data-testid=generated-feedback]").count() == 0, "the last task's verdict stayed"

    # The other generated lesson opens at its own first task, not at this lesson's second.
    switch_to(second)
    page.locator("[data-testid=generated-task][data-task=percent-of][data-mode=guided]").wait_for(timeout=T)
    assert "Task 1 of 4" in task.inner_text()
    assert task.locator("input").first.input_value() == ""
    dump(page, run_dir, "generated-two")
    guard.check("generated two lessons")
    ctx.close()


def edit_provider(page, pid: str):
    page.locator(f"[data-testid=provider-row][data-id='{pid}'] [data-testid=provider-edit]").click()
    page.locator("[data-testid=provider-form]").wait_for(timeout=T)


def close_provider_sheet(page):
    page.keyboard.press("Escape")
    page.locator("[data-testid=provider-form]").wait_for(state="hidden", timeout=T)


@pytest.mark.parametrize("browser_name", ALL)
def test_models_settings_never_show_a_key_and_forget_it_on_a_new_endpoint(
    launch, host_factory, model, run_dir, browser_name
):
    # One program is "installed" for this host, the others are not.
    fake_program(run_dir / "bin", "codex", "echo 'codex-cli 0.146.0'\n")
    host = host_factory()
    ctx, page, guard = open_desktop(launch(browser_name), host)
    note_planted(run_dir, "Models settings (key test)")
    goto(page, host.origin, "settings/models")
    # A CLI is offered exactly when the program is on this computer.
    codex = page.locator("[data-testid=detected-card][data-kind=codex_cli]")
    gemini = page.locator("[data-testid=detected-card][data-kind=gemini_cli]")
    page.locator("[data-testid=detected-card][data-kind=codex_cli][data-status=ready]").wait_for(timeout=T)
    page.locator("[data-testid=detected-card][data-kind=gemini_cli][data-status=missing]").wait_for(timeout=T)
    assert codex.locator("[data-testid=detected-use]").count() == 1
    assert gemini.locator("button").count() == 0

    pid = add_provider(page, model)
    assert CANARY_KEY not in page.content()
    page.reload(wait_until="load")
    page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=T)
    row = page.locator(f"[data-testid=provider-row][data-id='{pid}']")
    row.locator("[data-testid=provider-key-state][data-has-key=true]").wait_for(timeout=T)
    edit_provider(page, pid)
    assert page.locator("[data-testid=provider-key]").input_value() == ""
    assert CANARY_KEY not in page.content()
    close_provider_sheet(page)
    row.locator("[data-testid=provider-test]").click()
    res = row.locator("[data-testid=provider-test-result]")
    res.wait_for(timeout=T)
    assert res.get_attribute("data-code") == "ok"

    # A new endpoint origin clears the key: said before saving, and the test that follows the
    # save reaches the new origin without it.
    edit_provider(page, pid)
    other = model.endpoint.replace("127.0.0.1", "localhost")
    page.locator("[data-testid=provider-endpoint]").fill(other)
    assert page.locator("[data-testid=provider-key-will-clear]").is_visible()
    page.locator("[data-testid=provider-save-test]").click()
    page.locator("[data-testid=provider-error][data-code=http_unauthorized]").wait_for(timeout=T)
    close_provider_sheet(page)
    row.locator("[data-testid=provider-key-state][data-has-key=false]").wait_for(timeout=T)
    dump(page, run_dir, "models")

    # Keys live in memory only: after a host restart the profile is back, the key is not.
    edit_provider(page, pid)
    page.locator("[data-testid=provider-key]").fill(CANARY_KEY)
    page.locator("[data-testid=provider-save-test]").click()
    page.locator("[data-testid=provider-form]").wait_for(state="hidden", timeout=T)
    row.locator("[data-testid=provider-key-state][data-has-key=true]").wait_for(timeout=T)
    settle(page)
    ctx.close()
    host.stop()
    host2 = host_factory()
    ctx, page, guard = open_desktop(launch(browser_name), host2, route="settings/models")
    row = page.locator(f"[data-testid=provider-row][data-id='{pid}']")
    row.locator("[data-testid=provider-key-state][data-has-key=false]").wait_for(timeout=T)
    assert page.locator("[data-testid=keyring-toggle]").count() == 1
    assert CANARY_KEY not in page.content()
    dump(page, run_dir, "models-after-restart")

    # Remove asks first (Escape keeps it); once removed, focus is on the list's heading.
    row.locator("[data-testid=provider-remove]").click()
    dialog = page.get_by_role("dialog", name=re.compile("Remove Fixture model"))
    dialog.wait_for(timeout=T)
    focused_on(page, "a.dataset.testid === 'provider-remove-cancel'")
    page.keyboard.press("Escape")
    dialog.wait_for(state="hidden", timeout=T)
    assert row.count() == 1
    row.locator("[data-testid=provider-remove]").click()
    page.locator("[data-testid=provider-remove-confirm]").click()
    row.wait_for(state="detached", timeout=T)
    assert provider_row(page, "Fixture model").count() == 0
    focused_on(page, "a.tagName === 'H2' && a.textContent.trim() === 'Connected providers'")
    guard.check("models")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_pdf_import_shows_a_preview_before_attach(launch, host, run_dir, browser_name):
    ctx, page, guard = open_desktop(launch(browser_name), host, route="library")
    page.locator("[data-testid=library-import-pdf]").click()
    pdf = page.locator("[data-testid=preview-pdf]")
    pdf.wait_for(timeout=T)
    assert "2 pages" in pdf.inner_text(), pdf.inner_text()
    text = page.locator("[data-testid=preview-text]").inner_text()
    assert "derivative measures the rate of change" in text, text
    assert "tangent line" in text
    assert "sample" not in (page.locator("[data-testid=imported-list]").all_inner_texts() or [""])[0]
    page.locator("[data-testid=import-attach]").click()
    page.wait_for_function(
        "() => (document.querySelector('[data-testid=imported-list]')?.textContent || '').includes('sample')",
        timeout=T,
    )
    dump(page, run_dir, "library")
    guard.check("pdf")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_skill_switch_and_edited_instruction_reach_the_tutor(launch, host, open_model, run_dir, browser_name):
    model = open_model
    ctx, page, guard = open_desktop(launch(browser_name), host)
    add_provider(page, model, key=None)
    goto(page, host.origin, "skills")
    tutoring(page)
    # Free chat is governed by the question skill (docs/tutor.md, Free chat): switch it off.
    switch = page.locator("[data-testid=skill-switch][data-skill=question]")
    switch.wait_for(timeout=T)
    switch.click()
    page.wait_for_function(
        "() => document.querySelector('[data-testid=skill-switch][data-skill=question]').getAttribute('aria-checked') === 'false'"
        " || !document.querySelector('[data-testid=skill-switch][data-skill=question] input:checked')",
        timeout=T,
    )
    open_sine(page)
    page.locator("[data-testid=composer-input]").fill("Why is the sky blue?")
    page.locator("[data-testid=composer-send]").click()
    error = page.locator("[data-testid=chat-error][data-code=skill_off]").last
    error.wait_for(timeout=T)
    assert error.locator("[data-testid=chat-error-skills]").is_visible()
    assert page.locator("[data-testid=consent-sheet][open]").count() == 0
    assert model.requests() == []

    # The instruction of the question skill is editable and saved; the chat keeps its fixed prompt.
    goto(page, host.origin, "skills")
    tutoring(page)
    page.locator("[data-testid=skill-switch][data-skill=question]").click()
    page.wait_for_function(
        "() => document.querySelector('[data-testid=skill-switch][data-skill=question]').getAttribute('aria-checked') === 'true'"
        " || !!document.querySelector('[data-testid=skill-switch][data-skill=question] input:checked')",
        timeout=T,
    )
    page.locator("[data-testid=skill-row][data-skill=question]").first.get_by_role("button").first.click()
    instruction_field = page.locator("[data-testid=skill-instruction]")
    instruction_field.wait_for(timeout=T)
    assert page.locator("[data-testid=skill-locked]").count() >= 3
    instruction = "Point at one feature of the graph and stop there."
    instruction_field.fill(instruction)
    page.locator("[data-testid=skill-instruction-save]").click()
    page.wait_for_function(
        "() => { const b = document.querySelector('[data-testid=skill-instruction-reset]'); return !!b && !b.disabled }",
        timeout=T,
    )
    saved = next(x for x in ipc(page, "tutor_skills_get") if x["id"] == "question")
    assert saved["instruction"] == instruction and saved["overridden"] is True
    page.keyboard.press("Escape")
    open_sine(page)
    model.script({"text": "Short wavelengths scatter more in air.", "chunks": 3})
    page.locator("[data-testid=composer-input]").fill("Why is the sky blue?")
    page.locator("[data-testid=composer-send]").click()
    done = page.locator("[data-testid=tutor-reply][data-source=model][data-state=done]").last
    done.wait_for(timeout=T)
    reqs = model.requests()
    assert len(reqs) == 1
    assert "Crastum chat prompt free-chat/2" in reqs[0]["system"]
    assert "Why is the sky blue?" in reqs[0]["user"]
    dump(page, run_dir, "skills")
    guard.check("skills")
    ctx.close()


@pytest.mark.parametrize("browser_name", ALL)
def test_local_tutor_answers_on_the_desktop_without_a_model(launch, host, run_dir, browser_name):
    ctx, page, guard = open_desktop(launch(browser_name), host)
    open_sine(page)
    page.locator("[data-testid=offline-chip]").first.click()
    reply = page.locator("[data-testid=tutor-reply][data-source=offline][data-state=done]").last
    reply.wait_for(timeout=T)
    assert reply.locator("[data-testid=reply-text]").inner_text().strip()
    assert page.locator("[data-testid=consent-sheet][open]").count() == 0
    own_topic(page, host.origin, "Knot theory")
    assert page.locator("[data-testid=own-build]").count() == 0
    assert page.locator("[data-testid=learner-message]").is_visible()
    assert page.locator("[data-testid=connect-card]").is_visible()
    assert page.locator("[data-testid=connect-key]").is_visible()
    dump(page, run_dir, "local")
    guard.check("desktop local")
    ctx.close()

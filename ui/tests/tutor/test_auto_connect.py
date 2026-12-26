"""Claude Code, Codex and OpenCode connect themselves when they are signed in (D-130, D-131): the app on the real host
commands, with stand-in programs in its PATH."""

from datetime import UTC, datetime, timedelta

import pytest
from playwright.sync_api import expect
from conftest import fake_program, open_desktop

T = 15000
ENGINES = ["chromium", "firefox", "webkit"]
CLAUDE = """case "$1" in
  --version) echo '2.1.354 (Claude Code)' ;;
  auth) echo '{"loggedIn":@SIGNED_IN@,"authMethod":"claude.ai","subscriptionType":"max"}' ;;
  *) case "$*" in *--system-prompt-file*) echo asked >> "@ASKED@"; exit 1 ;; esac
    while read -r line; do case "$line" in
      *initialize*) echo '{"type":"control_response","response":{"request_id":"1","response":{"models":[{"value":"default","displayName":"Default"},{"value":"opus","displayName":"Opus 5.6"},{"value":"fable","displayName":"Fable 5.2"},{"value":"haiku","displayName":"Haiku 5.5"}]}}}' ;;
      *get_usage*) echo '{"type":"control_response","response":{"request_id":"2","response":{"subscription_type":"max","rate_limits":{"five_hour":{"utilization":16,"resets_at":"@SOON@"},"seven_day":{"utilization":4,"resets_at":"@LATER@"}}}}}' ;;
    esac; done ;;
esac
"""
CODEX = """case "$1" in
  --version) echo 'codex-cli 0.177.4' ;;
  login) echo 'Logged in using ChatGPT' >&2 ;;
  app-server) while read -r line; do case "$line" in
      *'"initialize"'*) echo '{"id":1,"result":{}}' ;;
      *model/list*) echo '{"id":2,"result":{"data":[{"id":"gpt-6.3-astra","displayName":"GPT-6.3-Astra"},{"id":"gpt-6.2-sol","displayName":"GPT-6.2-Sol"}]}}' ;;
      *rateLimits*) echo '{"id":3,"result":{"rateLimits":{"planType":"plus","primary":{"usedPercent":0,"windowDurationMins":300,"resetsAt":@SOON@},"secondary":{"usedPercent":100,"windowDurationMins":10080,"resetsAt":@LATER@}}}}' ;;
    esac; done ;;
  *) exit 1 ;;
esac
"""


OPENCODE = """case "$1" in
  --version) echo 'opencode v2.5.1' ;;
  auth) echo '[{"id":"@SERVICE@","connections":[{"type":"credential","label":"API key"}]}]' ;;
  models) printf '%s\\n' @SERVICE@/beam-contributor @SERVICE@/glm-5.4 @SERVICE@/deepseek-v4.1-flash opencode/big-pickle ;;
  *) exit 1 ;;
esac
"""


def filled(script: str, stamp, **words) -> str:
    """The script with the times of its limits: in three hours and in three days."""
    now = datetime.now(UTC).replace(microsecond=0)
    words |= {"SOON": stamp(now + timedelta(hours=3)), "LATER": stamp(now + timedelta(days=3))}
    for k, v in words.items():
        script = script.replace(f"@{k}@", str(v))
    return script


@pytest.fixture
def programs(run_dir):
    """Puts the stand-ins in place; `asked` exists once Claude Code was started for a question."""

    class Programs:
        asked = run_dir / "asked"

        def claude(self, signed_in: bool):
            fake_program(run_dir / "bin", "claude", filled(CLAUDE, lambda t: t.isoformat(), SIGNED_IN=str(signed_in).lower(), ASKED=self.asked))

        def codex(self):
            fake_program(run_dir / "bin", "codex", filled(CODEX, lambda t: int(t.timestamp())))

        def opencode(self, service: str):
            fake_program(run_dir / "bin", "opencode", OPENCODE.replace("@SERVICE@", service))

    return Programs()


def answers(page) -> str:
    return page.get_by_test_id("model-switcher").inner_text()


def come_back(page):
    """The learner returns from a terminal (a few seconds later, which the clock here skips)."""
    page.evaluate("() => { const now = Date.now; Date.now = () => now() + 4000; window.dispatchEvent(new Event('focus')) }")


@pytest.mark.parametrize("browser_name", ENGINES)
def test_signed_in_programs_are_there_at_the_start(launch, host_factory, programs, run_dir, browser_name):
    programs.claude(True)
    programs.codex()
    ctx, page, guard = open_desktop(launch(browser_name), host_factory(connect=True), route="start")
    page.get_by_text("Connected: Claude Code CLI and Codex CLI").wait_for(timeout=T)
    assert page.get_by_test_id("connect-card").count() == 0
    assert "Claude" in answers(page)
    page.screenshot(path=str(run_dir / "start.png"), animations="disabled")
    page.get_by_test_id("model-switcher").click()
    menu = page.get_by_role("dialog", name="Choose the model that answers")
    page.screenshot(path=str(run_dir / "menu.png"), animations="disabled")
    menu.get_by_label("Codex CLI").first.wait_for(timeout=T)
    assert not programs.asked.exists(), "a program got a question nobody asked"
    guard.check("start")
    ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_a_sign_in_in_the_terminal_is_noticed_and_sends_nothing(launch, host_factory, programs, run_dir, browser_name):
    programs.claude(False)
    ctx, page, guard = open_desktop(launch(browser_name), host_factory(connect=True), route="start")
    line = page.get_by_test_id("connect-sign-in")
    line.wait_for(timeout=T)
    assert "claude" in line.locator("code").inner_text()
    assert page.get_by_test_id("connect-offer").count() == 0
    page.screenshot(path=str(run_dir / "signed-out.png"), animations="disabled")
    # A question from before: it is kept, and signing in elsewhere does not send it.
    page.get_by_test_id("start-input").fill("Why is the sky blue?")
    page.keyboard.press("Enter")
    page.get_by_test_id("own-topic").wait_for(timeout=T)
    page.get_by_test_id("connect-sign-in").wait_for(timeout=T)
    programs.claude(True)
    come_back(page)
    page.get_by_text("Connected: Claude Code CLI").wait_for(timeout=T)
    page.get_by_test_id("own-ask").wait_for(timeout=T)
    assert not programs.asked.exists(), "the kept question went out by itself"
    page.get_by_test_id("own-ask").click()
    page.wait_for_function("() => !document.querySelector('[data-testid=own-ask]')")
    guard.check("sign-in")
    ctx.close()


@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("size", [(1440, 900), (393, 873)], ids=["wide", "narrow"])
def test_the_subscription_is_shown_where_the_model_is_chosen(launch, host_factory, programs, run_dir, size, theme):
    programs.claude(True)
    programs.codex()
    ctx, page, guard = open_desktop(launch("chromium"), host_factory(connect=True), route="settings/models", viewport=size)
    now = page.get_by_test_id("answers-now")
    expect(now).to_contain_text("Claude Max", timeout=T)
    if theme == "light":
        page.evaluate("document.documentElement.dataset.theme = 'light'")
    limits = now.get_by_test_id("limits").locator("li")
    expect(limits).to_have_count(2)
    expect(limits.nth(0)).to_contain_text("84% left · resets")
    expect(limits.nth(1)).to_contain_text("1 week")
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    page.screenshot(path=str(run_dir / "models.png"), animations="disabled")
    page.get_by_test_id("settings-close").click()
    if size[0] < 960:
        page.locator("[data-testid=header] [data-sidebar-toggle]").click()
    page.get_by_test_id("model-switcher").click()
    menu = page.get_by_role("dialog", name="Choose the model that answers")
    # The models are those the program lists, by their full names.
    names = menu.locator("[data-testid=model-option] .name")
    expect(names).to_have_text(["Default model", "Opus 5.6", "Fable 5.2", "Haiku 5.5"])
    page.screenshot(path=str(run_dir / "menu-claude.png"), animations="disabled")
    menu.get_by_label("Codex CLI").first.click()
    expect(menu.get_by_test_id("plan")).to_contain_text("ChatGPT Plus")
    expect(menu.get_by_test_id("limits")).to_contain_text("used up until")
    expect(names).to_have_text(["Default model", "GPT-6.3 Astra", "GPT-6.2 Sol"])
    page.screenshot(path=str(run_dir / "menu-codex.png"), animations="disabled")
    assert not programs.asked.exists(), "a program got a question nobody asked"
    guard.check("subscription")
    ctx.close()


def test_check_again_connects_and_sends_the_question_the_learner_waits_for(launch, host_factory, programs):
    programs.claude(False)
    ctx, page, _guard = open_desktop(launch("chromium"), host_factory(connect=True), route="start")
    page.get_by_test_id("connect-sign-in").wait_for(timeout=T)
    page.get_by_test_id("start-input").fill("Why is the sky blue?")
    page.keyboard.press("Enter")
    page.get_by_test_id("own-topic").wait_for(timeout=T)
    card = page.get_by_test_id("connect-card")
    again = card.get_by_role("button", name="Check again")
    again.click()
    expect(again).to_be_enabled(timeout=T)  # looked at, and still signed out
    programs.claude(True)
    again.click()
    page.get_by_text("Connected: Claude Code CLI").wait_for(timeout=T)
    for _ in range(100):
        if programs.asked.exists():
            break
        page.wait_for_timeout(50)
    assert programs.asked.exists(), "the question did not reach the program"
    ctx.close()


def test_a_removed_program_stays_away_and_can_be_connected_again(launch, host_factory, programs, run_dir):
    programs.claude(True)
    ctx, page, guard = open_desktop(launch("chromium"), host_factory(connect=True), route="settings/models")
    page.get_by_test_id("answers-now").get_by_text("Claude").first.wait_for(timeout=T)
    page.screenshot(path=str(run_dir / "models.png"), animations="disabled")
    page.get_by_test_id("answers-manage").click()
    page.get_by_test_id("provider-remove").click()
    page.get_by_test_id("provider-remove-confirm").click()
    page.get_by_test_id("detected-use").first.wait_for(timeout=T)
    page.reload(wait_until="load")
    page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=T)
    use = page.get_by_test_id("detected-use").first
    use.wait_for(timeout=T)
    page.wait_for_timeout(500)  # the look of the start is over
    assert use.is_visible()
    use.click()
    page.get_by_text("Claude Code CLI is connected").wait_for(timeout=T)
    guard.check("removed")
    ctx.close()


@pytest.mark.parametrize("size", [(1440, 900), (393, 873)], ids=["wide", "narrow"])
def test_opencode_go_connects_with_its_models_and_none_that_is_paid_with_data(launch, host_factory, programs, run_dir, size):
    programs.opencode("opencode-go")
    ctx, page, guard = open_desktop(launch("chromium"), host_factory(connect=True), route="settings/models", viewport=size)
    now = page.get_by_test_id("answers-now")
    expect(now).to_contain_text("DeepSeek V4.1 Flash", timeout=T)
    expect(now).to_contain_text("OpenCode Go")
    page.screenshot(path=str(run_dir / "opencode.png"), animations="disabled")
    page.get_by_test_id("settings-close").click()
    if size[0] < 960:
        page.locator("[data-testid=header] [data-sidebar-toggle]").click()
    page.get_by_test_id("model-switcher").click()
    menu = page.get_by_role("dialog", name="Choose the model that answers")
    # No "Default model": the program would choose one itself.
    expect(menu.locator("[data-testid=model-option] .name")).to_have_text(["DeepSeek V4.1 Flash", "GLM 5.4"])
    page.screenshot(path=str(run_dir / "opencode-menu.png"), animations="disabled")
    guard.check("opencode")
    ctx.close()


def test_opencode_with_a_paid_key_asks_which_model_may_answer(launch, host_factory, programs, run_dir):
    programs.opencode("openrouter")
    ctx, page, guard = open_desktop(launch("chromium"), host_factory(connect=True), route="settings/models")
    card = page.locator("[data-testid=detected-card][data-kind=opencode_cli]")
    card.get_by_label("Model").select_option("openrouter/glm-5.4")
    page.screenshot(path=str(run_dir / "opencode-paid.png"), animations="disabled")
    card.get_by_test_id("detected-use").click()
    page.get_by_text("OpenCode CLI is connected").wait_for(timeout=T)
    expect(page.get_by_test_id("answers-now")).to_contain_text("openrouter/glm-5.4")
    page.screenshot(path=str(run_dir / "opencode-paid-connected.png"), animations="disabled")
    guard.check("opencode-paid")
    ctx.close()


def test_opencode_without_a_sign_in_it_can_use_says_why(launch, host_factory, programs, run_dir):
    fake_program(run_dir / "bin", "opencode", """case "$1" in --version) echo 'opencode v2.5.1' ;; auth) echo '[]' ;; models) echo opencode/big-pickle ;; esac""")
    ctx, page, guard = open_desktop(launch("chromium"), host_factory(connect=True), route="settings/models")
    page.locator("[data-testid=maker-row]", has_text="OpenCode").click()
    page.get_by_text("OpenCode has no sign-in Crastum can use").wait_for(timeout=T)
    page.screenshot(path=str(run_dir / "opencode-unseen.png"), animations="disabled")
    guard.check("opencode-unseen")
    ctx.close()


def failing_claude(run_dir, asked, says: str):
    """Claude Code that answers a question with its own error; its limit is used up only after the first question."""
    before = '"five_hour":{"utilization":16'
    script = filled(CLAUDE, lambda t: t.isoformat(), SIGNED_IN="true", ASKED=asked)
    result = '{"type":"result","subtype":"success","is_error":true,"session_id":"s1","result":"%s"}' % says
    script = script.replace("""*--system-prompt-file*) echo asked >> "%s"; exit 1 ;;""" % asked, """*--system-prompt-file*) echo asked >> "%s"
      while read -r line; do :; done
      echo '{"type":"system","subtype":"init","session_id":"s1"}'
      echo '%s'
      exit 1 ;;""" % (asked, result))
    assert result in script and before in script
    script = script.replace(before, before.replace("16", "'$used'"))
    fake_program(run_dir / "bin", "claude", f'used=16; [ -e "{asked}" ] && used=100\n{script}')


@pytest.mark.parametrize("size", [(1440, 900), (393, 873)], ids=["wide", "narrow"])
@pytest.mark.parametrize("browser_name", ENGINES)
def test_a_reached_limit_says_until_when_and_a_gone_model_offers_the_picker(launch, host_factory, run_dir, browser_name, size):
    asked = run_dir / "asked"
    failing_claude(run_dir, asked, "You have hit your usage limit.")
    ctx, page, guard = open_desktop(launch(browser_name), host_factory(connect=True), route="start", viewport=size)
    page.get_by_text("Connected: Claude Code CLI").wait_for(timeout=T)
    page.get_by_test_id("start-input").fill("Why is the sky blue?")
    page.keyboard.press("Enter")
    limit = page.locator("[data-testid=chat-error][data-code=cli_rate_limited]")
    # The program said 84 % left before the question: the time comes from an answer read after it.
    expect(limit).to_contain_text("Claude's limit is reached, back ", timeout=T)
    page.screenshot(path=str(run_dir / "limit.png"), animations="disabled")
    failing_claude(run_dir, asked, "There is an issue with the selected model (claude-opus-9-9).")
    limit.get_by_test_id("chat-error-retry").click()
    gone = page.locator("[data-testid=chat-error][data-code=cli_model_unavailable]")
    expect(gone).to_contain_text("This model no longer answers. Choose another one.", timeout=T)
    assert gone.get_by_test_id("chat-error-retry").count() == 0
    page.screenshot(path=str(run_dir / "gone.png"), animations="disabled")
    gone.get_by_test_id("chat-error-switch").click()
    page.get_by_role("dialog", name="Choose the model that answers").wait_for(timeout=T)
    page.screenshot(path=str(run_dir / "picker.png"), animations="disabled")
    assert asked.read_text().count("asked") == 2, "a question went out by itself"
    guard.check("limit and model")
    ctx.close()

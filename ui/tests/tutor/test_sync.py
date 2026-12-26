"""Settings > Data > Sync (D-110, docs/sync.md) on the desktop bundle.

The fixture host runs the real sync commands against `fake_bucket`, a bucket in memory on
loopback. It has no keyring and no background worker, so the first run happens on "Sync now",
and its `sync_watch` stream stays open (statuses arrive on it). States the fixture cannot reach are answered in the
browser (`answer`).

    cargo build -p atlas-desktop --examples
"""

from __future__ import annotations

import json
import re
import subprocess
import time

import pytest

from conftest import dump, open_desktop
from support import AXE, ROOT, THEME_KEY

FAKE_BUCKET = ROOT / "target" / "debug" / "examples" / "fake_bucket"
KEY_ID = "AKIDFIXTURE"
SECRET = "CANARY-SYNC-SECRET-91ac4e"
PASSPHRASE = "canary passphrase 5d2e"
WRONG = "not the passphrase 77"
T = 30000


@pytest.fixture
def new_bucket():
    """Starts an empty fake bucket and returns its endpoint."""
    assert FAKE_BUCKET.is_file(), "build it first: cargo build -p atlas-desktop --examples"
    procs = []

    def start():
        proc = subprocess.Popen([str(FAKE_BUCKET)], stdout=subprocess.PIPE, text=True)
        procs.append(proc)
        line = proc.stdout.readline().strip()
        m = re.fullmatch(r"fake-bucket listening (http://127\.0\.0\.1:\d+) bucket test", line)
        assert m, f"fake bucket did not start: {line!r}"
        return m.group(1)

    yield start
    for proc in procs:
        proc.terminate()
        proc.wait(10)


@pytest.fixture
def bucket(new_bucket):
    return new_bucket()


@pytest.fixture
def desktop(launch, host_factory):
    """Opens Settings > Data; every page is checked for console errors at the end."""
    opened = []
    host = host_factory()

    def start(viewport=(1440, 900), route="settings/data"):
        ctx, page, guard = open_desktop(launch("chromium"), host, viewport=viewport, route=route)
        opened.append((ctx, guard))
        return page

    start.host = host
    yield start
    for ctx, guard in opened:
        guard.check("sync")
        ctx.close()


def tid(page, name):
    return page.locator(f"[data-testid={name}]")


def focused(page):
    return page.evaluate("document.activeElement?.dataset.testid ?? document.activeElement?.tagName")


def to_section(page, tab):
    """Another section of Settings with real controls: the rail, or the list of a narrow window."""
    rail = tid(page, f"settings-nav-{tab}")
    if rail.is_visible():
        rail.click()
    else:
        tid(page, "settings-up").click()
        tid(page, f"settings-home-{tab}").click()


def wait_state(page, state):
    page.wait_for_selector(f"[data-testid=sync-status][data-state={state}]", timeout=T)


def wait_focus(page, name):
    page.wait_for_function("n => document.activeElement?.dataset.testid === n", arg=name, timeout=T)


def settled(page):
    """No call is in flight (the shim does not count the `sync_watch` stream): what is on screen
    is what the host last answered."""
    page.wait_for_function("() => window.__ATLAS_INFLIGHT__ === 0", timeout=T)


def sheet_closed(page):
    page.wait_for_function("() => !document.querySelector('[data-testid=sync-sheet]').open", timeout=T)


def sheet_ready(page):
    page.wait_for_selector("[data-testid=sync-sheet][data-state=open]", timeout=T)


def assert_gone(page, *secrets):
    """Nowhere in the markup, in a field or in the browser's storage."""
    held = page.evaluate(
        """() => [
            document.documentElement.outerHTML,
            ...[...document.querySelectorAll('input, textarea')].map((e) => e.value),
            JSON.stringify(localStorage), JSON.stringify(sessionStorage), location.href,
        ].join('\\n')"""
    )
    for s in secrets:
        assert s not in held, f"{s[:6]}... is still in the page"


def fill_access(page, endpoint, bucket="test"):
    tid(page, "sync-field-endpoint").fill(endpoint)
    tid(page, "sync-field-bucket").fill(bucket)
    tid(page, "sync-field-access_key_id").fill(KEY_ID)
    tid(page, "sync-field-secret_access_key").fill(SECRET)


def connect(page, endpoint, passphrase=PASSPHRASE):
    tid(page, "sync-access").click()
    sheet_ready(page)
    fill_access(page, endpoint)
    tid(page, "sync-check").click()
    tid(page, "sync-field-passphrase").fill(passphrase)
    if tid(page, "sync-field-repeat").count():
        tid(page, "sync-field-repeat").fill(passphrase)
    tid(page, "sync-save").click()
    sheet_closed(page)


def answer(page, command, value=None, *, err=None):
    body = json.dumps({"err": err} if err else {"ok": value})
    page.route(f"**/invoke/{command}", lambda r: r.fulfill(status=200, content_type="application/json", body=body))


def status_of(state, **over):
    return {"state": state, "code": None, "last_synced_utc": None, "waiting_out": 0, "waiting_in": 0, "stopped": [], **over}


def no_sideways_scroll(page):
    assert page.evaluate(
        """() => [document.documentElement, ...document.querySelectorAll('dialog[open] [role=region]')]
                 .every((e) => e.scrollWidth <= e.clientWidth)"""
    )


def test_connect_sync_disconnect_and_reconnect_by_keyboard(desktop, bucket, run_dir):
    page = desktop()
    wait_state(page, "off")
    keys = page.keyboard

    tid(page, "backup-import").focus()
    keys.press("Tab")
    assert focused(page) == "sync-access"
    keys.press("Enter")
    sheet_ready(page)
    wait_focus(page, "sync-field-endpoint")

    # Escape closes, focus returns, nothing typed stays.
    keys.type(bucket)
    tid(page, "sync-field-secret_access_key").fill(SECRET)
    keys.press("Escape")
    sheet_closed(page)
    wait_focus(page, "sync-access")
    assert_gone(page, SECRET)

    keys.press("Enter")
    sheet_ready(page)
    wait_focus(page, "sync-field-endpoint")
    assert tid(page, "sync-field-endpoint").input_value() == ""
    assert tid(page, "sync-field-region").input_value() == "auto"
    for name, text in (("endpoint", bucket), ("bucket", "test"), ("region", None), ("access_key_id", KEY_ID), ("secret_access_key", SECRET)):
        assert focused(page) == f"sync-field-{name}"
        if text:
            keys.type(text)
        if name != "secret_access_key":
            keys.press("Tab")
    secret = tid(page, "sync-field-secret_access_key")
    assert secret.get_attribute("type") == "password"
    assert secret.get_attribute("autocomplete") == "off"
    keys.press("Enter")

    # A new bucket: the passphrase twice.
    wait_focus(page, "sync-field-passphrase")
    assert tid(page, "sync-remember").is_disabled()
    assert "no keyring" in tid(page, "sync-form").inner_text()
    keys.type("short")
    keys.press("Enter")
    tid(page, "sync-problem").wait_for()
    assert tid(page, "sync-problem").inner_text() == "Use at least 10 characters."
    assert focused(page) == "sync-field-passphrase"
    tid(page, "sync-field-passphrase").fill(PASSPHRASE)
    keys.press("Enter")
    page.wait_for_function("() => document.querySelector('[data-testid=sync-problem]')?.textContent.includes('differ')")
    wait_focus(page, "sync-field-repeat")

    # Back keeps what was entered, on both steps.
    tid(page, "sync-back").focus()
    keys.press("Enter")
    wait_focus(page, "sync-field-endpoint")
    assert tid(page, "sync-field-secret_access_key").input_value() == SECRET
    keys.press("Enter")
    wait_focus(page, "sync-field-passphrase")
    assert tid(page, "sync-field-passphrase").input_value() == PASSPHRASE
    tid(page, "sync-field-repeat").focus()
    keys.type(PASSPHRASE)
    keys.press("Enter")

    sheet_closed(page)
    wait_state(page, "idle")
    wait_focus(page, "sync-status")
    page.get_by_text("Bucket connected.").wait_for()
    assert "Connected" in tid(page, "sync-status").inner_text()
    assert_gone(page, SECRET, PASSPHRASE, KEY_ID)

    keys.press("Tab")
    assert focused(page) == "sync-run"
    keys.press("Enter")
    page.get_by_text("In sync with your bucket", exact=True).wait_for(timeout=T)
    text = tid(page, "sync-status").inner_text()
    assert "Last synced" in text and "Bucket test" in text
    assert focused(page) == "sync-run"
    dump(page, run_dir, "in-sync")

    # Disconnect asks first, on the safe answer. The backup buttons of this device sit between
    # "Sync now" and the bucket's own buttons.
    for want in ("backup-export", "backup-import", "sync-access", "sync-disconnect"):
        keys.press("Tab")
        assert focused(page) == want
    keys.press("Enter")
    wait_focus(page, "sync-disconnect-cancel")
    keys.press("Escape")
    wait_focus(page, "sync-disconnect")
    wait_state(page, "idle")
    keys.press("Enter")
    wait_focus(page, "sync-disconnect-cancel")
    keys.press("Tab")
    assert focused(page) == "sync-disconnect-confirm"
    keys.press("Enter")
    wait_state(page, "off")
    wait_focus(page, "sync-status")
    assert tid(page, "sync-disconnect").count() == 0

    # Again: the address is kept, the keys are not, and a wrong passphrase changes nothing.
    for want in ("backup-export", "backup-import", "sync-access"):
        keys.press("Tab")
        assert focused(page) == want
    keys.press("Enter")
    sheet_ready(page)
    wait_focus(page, "sync-field-access_key_id")
    assert tid(page, "sync-field-endpoint").input_value() == bucket
    assert tid(page, "sync-field-bucket").input_value() == "test"
    assert tid(page, "sync-field-secret_access_key").input_value() == ""
    keys.type(KEY_ID)
    keys.press("Tab")
    keys.type(SECRET)
    keys.press("Enter")
    wait_focus(page, "sync-field-passphrase")
    assert tid(page, "sync-field-repeat").count() == 0
    keys.press("Enter")
    assert tid(page, "sync-problem").inner_text() == "Enter the passphrase"
    keys.type(WRONG)
    keys.press("Enter")
    page.wait_for_function(
        "() => document.querySelector('[data-testid=sync-problem]')?.textContent.includes('does not open')", timeout=T
    )
    wait_focus(page, "sync-field-passphrase")
    assert tid(page, "sync-sheet").get_attribute("data-state") == "open"
    wait_state(page, "off")
    tid(page, "sync-field-passphrase").fill(PASSPHRASE)
    keys.press("Enter")
    sheet_closed(page)
    wait_state(page, "idle")
    wait_focus(page, "sync-status")
    assert_gone(page, SECRET, PASSPHRASE, WRONG, KEY_ID)

    # No keyring here: neither secret reaches the disk.
    for f in desktop.host.data.rglob("*"):
        if f.is_file():
            raw = f.read_bytes()
            assert SECRET.encode() not in raw and PASSPHRASE.encode() not in raw, f.name


def test_a_refused_bucket_is_shown_at_its_field(desktop, bucket):
    page = desktop()
    tid(page, "sync-access").click()
    sheet_ready(page)
    tid(page, "sync-check").click()
    wait_focus(page, "sync-field-endpoint")
    assert tid(page, "sync-problem").inner_text() == "Fill in this field."
    for endpoint, name, field, words in (
        ("ftp://nowhere", "test", "endpoint", "https://"),
        (bucket, "Bad Name", "bucket", "not a valid bucket name"),
        (bucket, "absent", "bucket", "no bucket with this name"),
        ("http://127.0.0.1:1", "test", None, "cannot be reached"),
    ):
        fill_access(page, endpoint, name)
        tid(page, "sync-check").click()
        page.wait_for_function(
            "w => document.querySelector('[data-testid=sync-problem]')?.textContent.includes(w)", arg=words, timeout=T
        )
        problem = tid(page, "sync-problem")
        assert problem.get_attribute("role") == "alert"
        wait_focus(page, f"sync-field-{field}" if field else "sync-problem")
        if field:
            assert tid(page, f"sync-field-{field}").get_attribute("aria-invalid") == "true"


def test_one_request_per_action_and_a_closed_form_stays_closed(desktop, bucket):
    page = desktop()
    held = []
    page.route("**/invoke/sync_test", lambda r: held.append(r))
    tid(page, "sync-access").click()
    sheet_ready(page)
    fill_access(page, bucket)
    tid(page, "sync-check").dblclick()
    page.wait_for_function("() => document.querySelector('[data-testid=sync-check]').textContent.includes('Checking')")
    tid(page, "sync-field-secret_access_key").press("Enter")
    assert focused(page) != "BODY"
    assert len(held) == 1

    page.keyboard.press("Escape")
    sheet_closed(page)
    held[0].continue_()
    settled(page)
    assert not page.evaluate("document.querySelector('[data-testid=sync-sheet]').open")
    assert_gone(page, SECRET)
    tid(page, "sync-access").click()
    sheet_ready(page)
    assert tid(page, "sync-form").get_attribute("data-step") == "access"
    assert tid(page, "sync-check").inner_text() == "Check bucket"
    page.keyboard.press("Escape")
    sheet_closed(page)
    page.unroute("**/invoke/sync_test")

    # A run keeps the focus on its button and takes one press.
    connect(page, bucket)
    runs = []
    page.route("**/invoke/sync_now", lambda r: runs.append(r))
    run = tid(page, "sync-run")
    run.focus()
    page.keyboard.press("Enter")
    wait_state(page, "syncing")
    page.keyboard.press("Enter")
    run.click(force=True)
    assert run.get_attribute("aria-disabled") == "true"
    assert focused(page) == "sync-run"
    assert len(runs) == 1
    runs[0].continue_()
    wait_state(page, "idle")
    assert focused(page) == "sync-run"


def test_a_failed_load_says_why_and_can_be_retried(desktop):
    page = desktop(route="settings/interface")
    answer(page, "sync_config_get", err={"code": "busy", "message": "locked", "retryable": True})
    to_section(page, "data")
    wait_state(page, "failed")
    assert len(tid(page, "sync-status").inner_text().split("\n")) >= 2
    page.unroute("**/invoke/sync_config_get")
    tid(page, "sync-retry").focus()
    page.keyboard.press("Enter")
    wait_state(page, "off")
    wait_focus(page, "sync-status")


LONG = "a-very-long-bucket-name-without-any-break-" + "x" * 21


@pytest.mark.parametrize("width", [360, 393])
def test_every_answered_state_fits_a_phone(desktop, width):
    page = desktop(viewport=(width, 800), route="settings/interface")
    config = {"configured": True, "endpoint": "https://e.example", "bucket": LONG, "region": "auto", "remembered": False, "keyring_available": True}
    stopped = [{"device": "d1", "code": "brand_new_code"}]
    cases = (
        (status_of("idle", last_synced_utc=int(time.time() * 1000), waiting_out=3, waiting_in=1, stopped=stopped), ["run", "access", "disconnect"]),
        (status_of("syncing"), ["run", "access", "disconnect"]),
        (status_of("waiting", code="offline", waiting_out=1), ["run", "access", "disconnect"]),
        (status_of("attention", code="needs_credentials"), ["access", "disconnect"]),
        (status_of("attention", code="clock_skew"), ["run", "access", "disconnect"]),
        (status_of("paused_restore"), ["run", "disconnect"]),
    )
    for status, actions in cases:
        to_section(page, "interface")
        page.unroute("**/invoke/sync_status")
        answer(page, "sync_config_get", config)
        answer(page, "sync_status", status)
        to_section(page, "data")
        settled(page)
        wait_state(page, status["state"])
        shown = [a for a in ("run", "access", "disconnect") if tid(page, f"sync-{a}").count()]
        assert shown == actions, status
        text = tid(page, "sync-status").inner_text()
        assert "brand_new_code" not in text and "needs_credentials" not in text and "clock_skew" not in text
        no_sideways_scroll(page)


def axe_violations(page, selector):
    page.evaluate(AXE.read_text())
    return page.evaluate(
        "async s => (await window.axe.run(s, { resultTypes: ['violations'] })).violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(' ')}`)",
        selector,
    )


def test_screens_in_both_themes(desktop, new_bucket, runs_root):
    shots = runs_root.parent / f"shots-sync-{time.strftime('%Y%m%d-%H%M%S')}"
    shots.mkdir(parents=True, exist_ok=False)
    for width, height in ((1440, 900), (393, 851)):
        for theme in ("dark", "light"):
            bucket = new_bucket()
            page = desktop(viewport=(width, height))
            page.evaluate("([k, v]) => localStorage.setItem(k, v)", [THEME_KEY, theme])
            page.reload()
            page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=T)
            page.wait_for_selector("[data-testid=sync-status]:not([data-state=loading])", timeout=T)
            settled(page)

            def shot(name, selector=None):
                page.wait_for_timeout(250)
                no_sideways_scroll(page)
                page.screenshot(path=str(shots / f"{name}-{width}-{theme}.png"))
                if selector:
                    assert axe_violations(page, selector) == [], name

            def disconnect():
                tid(page, "sync-disconnect").click()
                tid(page, "sync-disconnect-confirm").click()
                wait_state(page, "off")
                page.get_by_text("Sync is off. Your data is still here.").wait_for()
                page.get_by_role("button", name="Dismiss").click()

            if tid(page, "sync-disconnect").count():
                disconnect()
            tid(page, "sync-status").scroll_into_view_if_needed()
            shot("off", "[data-testid=sync-status]")
            tid(page, "sync-access").click()
            sheet_ready(page)
            fill_access(page, bucket, "absent")
            tid(page, "sync-check").click()
            tid(page, "sync-problem").wait_for(timeout=T)
            shot("step1-refused", "[data-testid=sync-sheet]")
            tid(page, "sync-field-bucket").fill("test")
            tid(page, "sync-check").click()
            wait_focus(page, "sync-field-passphrase")
            shot("step2-new", "[data-testid=sync-sheet]")
            tid(page, "sync-field-passphrase").fill(PASSPHRASE)
            tid(page, "sync-field-repeat").fill(PASSPHRASE)
            tid(page, "sync-save").click()
            sheet_closed(page)
            tid(page, "sync-run").click()
            page.get_by_text("In sync with your bucket", exact=True).wait_for(timeout=T)
            tid(page, "sync-status").scroll_into_view_if_needed()
            shot("idle", "[data-testid=sync-status]")
            disconnect()
            tid(page, "sync-access").click()
            sheet_ready(page)
            tid(page, "sync-field-access_key_id").fill(KEY_ID)
            tid(page, "sync-field-secret_access_key").fill(SECRET)
            shot("step1", "[data-testid=sync-sheet]")
            tid(page, "sync-check").click()
            wait_focus(page, "sync-field-passphrase")
            shot("step2-existing", "[data-testid=sync-sheet]")
    print(f"screenshots: {shots}")

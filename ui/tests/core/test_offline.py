"""The web demo makes no external requests: the core runs from the bundled WASM and the data
stays in the browser. Every request outside the local origin is recorded and aborted."""

from __future__ import annotations

import re

import pytest

from answers import enter, open_lesson, pack, per_browser, right_value
from support import BROWSERS, DIST, ROUTES, goto, open_app

# Absolute URLs a bundle may carry as text, never fetched: XML namespaces, Svelte's error
# documentation links inside its error messages, the tracker `marked` names in an error of its
# own, and the endpoints the provider form offers (screens/settings/models/presets.ts).
TEXT_ONLY = re.compile(
    r"^(http://www\.w3\.org/|https://svelte\.dev/e/|https://github\.com/markedjs/marked\.$"
    r"|http://127\.0\.0\.1:11434$|https://example\.org/v1$"
    r"|https://(api\.anthropic\.com|api\.openai\.com/v1|openrouter\.ai/api/v1"
    r"|generativelanguage\.googleapis\.com/v1beta/openai)$)"
)


def test_bundle_names_no_external_url():
    urls = set()
    for f in DIST.rglob("*"):
        if f.suffix in (".js", ".css", ".html", ".json", ".webmanifest"):
            urls |= set(re.findall(r"https?://[^\s\"'`)<>\\]+", f.read_text(errors="replace")))
    external = sorted(u for u in urls if not TEXT_ONLY.match(u))
    assert not external, f"the web build names external URLs: {external[:10]}"
    assert any(DIST.rglob("*.wasm")), "the core ships inside the build"


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_every_screen_loads_with_no_external_request(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin)
    try:
        for route in ROUTES:
            goto(page, origin, route)
        guard.check(browser_name)
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", per_browser(*BROWSERS))
def test_grading_and_saving_work_with_the_network_off(launch, origin, browser_name):
    ctx, page, guard = open_app(launch(browser_name), origin, route="lesson&thread=t-ohm")
    try:
        open_lesson(page, origin, "ohm")
        # The other screens are files of their own, read right after the first one.
        page.wait_for_function(
            "() => performance.getEntriesByType('resource').some((r) => /KitScreen.*\\.js/.test(r.name) && r.responseEnd > 0)"
        )
        page.wait_for_load_state("networkidle")
        ctx.set_offline(True)
        task = pack("ohm")["tasks"][0]
        enter(page, "ohm", task["answer"], right_value(task["answer"]))
        page.locator("[data-testid=feedback-correct]").wait_for()
        stored = page.evaluate("JSON.parse(localStorage.getItem('atlas.store')).messages.filter(m => m.attempt_id).length")
        assert stored == 1, "the receipt is stored in the browser"
        guard.check(browser_name)
    finally:
        ctx.set_offline(False)
        ctx.close()

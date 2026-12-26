"""U5 to U7 (review 04ui): the error line with a Retry of the plan graph, the calibration
summary and the Solids lab, exercised in a browser. A port call is made to fail through the
test-only `?atlas_fault=` hook (ui/src/lib/bridge/fault.ts), which exists only in the test
build (`vite build --mode e2e`); the release bundle must not have it (test_release_bundle_has_no_fault_hook).
"""

from __future__ import annotations

import pytest
from answers import per_browser
from conftest import open_page
from playwright.sync_api import expect
from support import BROWSERS, DIST, open_weekly, run_axe

ENGINES = per_browser(*BROWSERS)
# The map of one topic cannot be read until `window.__restore()`: the request is stopped on its
# way into the core, on every read, so that the failure does not depend on how often it is read.
BROKEN_MAP = """(() => { const real = JSON.stringify; window.__restore = () => { JSON.stringify = real };
  JSON.stringify = (value, ...rest) => {
    if (value?.pack_id === 'atlas.parabola') throw new Error('unreadable')
    return real(value, ...rest)
  } })()"""


@pytest.mark.parametrize("browser_name", ENGINES)
def test_plan_map_error_line_and_retry(launch, fault_origin, shots, browser_name):
    ctx, page, guard = open_page(launch(browser_name), fault_origin, "?route=plan/route", init_script=BROKEN_MAP)
    try:
        open_weekly(page, "map")
        err = page.get_by_test_id("maps-error")
        expect(err).to_be_visible()
        expect(err.get_by_role("alert")).to_contain_text("Some maps could not be read.")
        # The topics stay on the map; only the one that failed is without squares.
        expect(page.locator("[data-testid=map-node]")).to_have_count(7)
        expect(page.locator("[data-testid=map-node][data-id=parabola] [data-category]")).to_have_count(0)
        expect(page.locator("[data-testid=map-node][data-id=slope] [data-category]").first).to_be_visible()
        # The failure is shown in place and stays: no toast to wait for.
        assert run_axe(page) == []
        page.screenshot(path=str(shots / f"plan-map-error-{browser_name}.png"))
        page.evaluate("window.__restore()")
        err.get_by_role("button", name="Retry").click()
        expect(page.get_by_test_id("maps-error")).to_have_count(0)
        for node in page.locator("[data-testid=map-node]").all():
            expect(node.locator("[data-category]").first).to_be_visible()
        # The button left with the line: focus is on a topic, not lost.
        assert page.evaluate("document.activeElement.dataset.testid") == "map-node"
        assert run_axe(page) == []
        # Only the injected failure was a page-level error: the guard saw nothing else.
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_topic_sheet_error_line_and_retry(launch, fault_origin, shots, browser_name):
    ctx, page, guard = open_page(launch(browser_name), fault_origin, "?route=plan/route&atlas_fault=knowledgeMap")
    try:
        open_weekly(page, "map")
        page.locator("[data-testid=map-node][data-id=slope]").click()
        err = page.get_by_test_id("topic-map-error")
        expect(err).to_be_visible()
        expect(err.get_by_role("alert")).to_have_text("Crastum could not finish this. Try again.")
        page.screenshot(path=str(shots / f"topic-sheet-error-{browser_name}.png"))
        page.evaluate("window.__atlasFault.clear()")
        err.get_by_role("button", name="Retry").click()
        expect(page.get_by_test_id("topic-map-error")).to_have_count(0)
        expect(page.locator("[data-testid=task-node]").first).to_be_visible()
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_calibration_error_line_and_retry(launch, fault_origin, shots, browser_name):
    ctx, page, guard = open_page(launch(browser_name), fault_origin, "?route=plan/confidence&atlas_fault=calibration:1")
    try:
        err = page.get_by_test_id("calibration-error")
        expect(err).to_be_visible()
        expect(err.get_by_role("alert")).to_have_text("Your confidence and results could not be read.")
        assert run_axe(page) == []
        page.screenshot(path=str(shots / f"calibration-error-{browser_name}.png"))
        err.get_by_role("button", name="Retry").click()
        expect(page.get_by_test_id("calibration-error")).to_have_count(0)
        assert page.evaluate("window.__atlasFault.calls()")["calibration"] == 2, "Retry did not call the port again"
        # The seed answered without a confidence, so the section shows its own empty or table state.
        expect(page.get_by_role("region", name="Confidence and results")).to_be_visible()
        assert run_axe(page) == []
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_lab_reading_error_line_and_retry(launch, fault_origin, shots, browser_name):
    ctx, page, guard = open_page(launch(browser_name), fault_origin, "?route=lab/solids&atlas_fault=labReading:1")
    try:
        err = page.get_by_test_id("result-error")
        expect(err).to_be_visible()
        expect(err).to_have_text("Crastum could not finish this. Try again.")
        assert run_axe(page) == []
        page.screenshot(path=str(shots / f"lab-reading-error-{browser_name}.png"))
        page.get_by_test_id("result-strip").get_by_role("button", name="Retry").click()
        expect(page.get_by_test_id("result-error")).to_have_count(0)
        expect(page.get_by_test_id("result-strip").locator("dl.metrics")).to_be_visible()
        # A slider move after the recovery reads normally again.
        page.get_by_role("slider", name="Height", exact=True).focus()
        page.keyboard.press("ArrowRight")
        expect(page.get_by_test_id("result-error")).to_have_count(0)
        assert run_axe(page) == []
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_lab_prediction_error_line_and_retry(launch, fault_origin, shots, browser_name):
    ctx, page, guard = open_page(launch(browser_name), fault_origin, "?route=lab/solids&atlas_fault=labPack:1")
    try:
        err = page.get_by_test_id("prediction-error")
        expect(err).to_be_visible()
        expect(err).to_have_text("Crastum could not finish this. Try again.")
        assert run_axe(page) == []
        page.screenshot(path=str(shots / f"lab-prediction-error-{browser_name}.png"))
        page.locator("[data-testid=prediction-error] ~ .retry").get_by_role("button", name="Retry").click()
        expect(page.get_by_test_id("prediction-error")).to_have_count(0)
        expect(page.get_by_test_id("prediction-prompt")).to_be_visible()
        # The question works after the recovery: a graded answer, as without the fault.
        page.get_by_role("button", name="It falls to one third").click()
        expect(page.get_by_test_id("prediction-feedback")).to_contain_text("Correct.")
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_a_persistent_fault_keeps_the_line_until_the_call_works(launch, fault_origin, browser_name):
    """A fault that does not go away is not retried silently: the line stays, Retry shows it
    again, and the screen recovers as soon as the call works."""
    ctx, page, guard = open_page(launch(browser_name), fault_origin, "?route=plan/confidence&atlas_fault=calibration")
    try:
        err = page.get_by_test_id("calibration-error")
        expect(err).to_be_visible()
        calls = page.evaluate("window.__atlasFault.calls()")["calibration"]
        for _ in range(2):
            err.get_by_role("button", name="Retry").click()
            # Retry reaches the port again (a Retry that does nothing would leave the count alone) ...
            page.wait_for_function("(n) => window.__atlasFault.calls().calibration > n", arg=calls)
            calls = page.evaluate("window.__atlasFault.calls()")["calibration"]
            # ... and the failure keeps the line.
            expect(err).to_be_visible()
        page.evaluate("window.__atlasFault.clear()")
        err.get_by_role("button", name="Retry").click()
        expect(page.get_by_test_id("calibration-error")).to_have_count(0)
        assert page.evaluate("window.__atlasFault.calls()")["calibration"] == calls + 1
        guard.check()
    finally:
        ctx.close()


@pytest.mark.parametrize("browser_name", ENGINES)
def test_the_release_bundle_ignores_the_fault_query(launch, origin, browser_name):
    """The same address on the release web bundle does nothing: no error line appears."""
    ctx, page, guard = open_page(launch(browser_name), origin, "?route=plan/confidence&atlas_fault=calibration")
    try:
        expect(page.get_by_role("region", name="Confidence and results")).to_be_visible()
        expect(page.get_by_test_id("calibration-error")).to_have_count(0)
        assert page.evaluate("typeof window.__atlasFault") == "undefined"
        guard.check()
    finally:
        ctx.close()


def test_release_bundle_has_no_fault_hook():
    for dist in (DIST,):
        hits = [p for p in dist.rglob("*.js") if b"atlas_fault" in p.read_bytes() or b"__atlasFault" in p.read_bytes()]
        assert hits == [], f"the fault hook is in a release bundle: {hits}"

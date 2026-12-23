"""Real-control steps of Settings > Models, shared by the tutor and the Studio suites (a module
of its own: it imports no `conftest`, whose name differs between the suites)."""

from __future__ import annotations

T = 20000  # ms: host and model round trips in slow engines


def settle(page):
    """Waits until no host call is in flight (fixture host only; see ipc_shim.js)."""
    page.wait_for_function("() => !(window.__ATLAS_INFLIGHT__ > 0)", timeout=T)


def open_add(page, preset: str):
    """Add provider: one click on a service opens its sheet."""
    page.locator(f"[data-testid=add-preset][data-preset={preset}]").click()
    page.locator("[data-testid=provider-form]").wait_for(timeout=T)


def fill_provider(page, *, label: str, endpoint: str, key: str | None, model: str = "fixture-model"):
    """Custom OpenAI-compatible: fills the sheet and presses Save & Test."""
    open_add(page, "compatible")
    page.locator("[data-testid=provider-label]").fill(label)
    page.locator("[data-testid=provider-endpoint]").fill(endpoint)
    if key is not None:
        page.locator("[data-testid=provider-key]").fill(key)
    page.locator("[data-testid=provider-model]").fill(model)
    page.locator("[data-testid=provider-save-test]").click()


def provider_row(page, label: str):
    heading = page.get_by_role("heading", name=label, exact=True)
    return page.locator("[data-testid=provider-row]").filter(has=heading)


def connected(page, label: str):
    """Waits for the sheet to close itself after a passed test; returns the provider's card."""
    page.locator("[data-testid=provider-form]").wait_for(state="hidden", timeout=T)
    row = provider_row(page, label)
    row.wait_for(timeout=T)
    return row


def open_advanced(page):
    """The folded part of the panel: slots, skills, cost meter."""
    box = page.locator("[data-testid=models-advanced]")
    if box.get_attribute("open") is None:
        box.locator("summary").click()

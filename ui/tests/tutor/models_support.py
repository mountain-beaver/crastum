"""Real-control steps of Settings > Models, shared by the tutor and the Studio suites (a module
of its own: it imports no `conftest`, whose name differs between the suites)."""

from __future__ import annotations

T = 20000  # ms: host and model round trips in slow engines


def settle(page):
    """Waits until no host call is in flight (fixture host only; see ipc_shim.js)."""
    page.wait_for_function("() => !(window.__ATLAS_INFLIGHT__ > 0)", timeout=T)


# The maker whose row holds the way of a preset.
MAKER_OF = {
    "gemini": "gemini",
    "anthropic": "claude",
    "openai": "openai",
    "openrouter": "openrouter",
    "ollama": "ollama",
    "compatible": "other",
    "cli": "other",
}


def expand(control):
    """Opens a panel by its toggle; one that is open stays open."""
    control.wait_for(timeout=T)
    if control.get_attribute("aria-expanded") != "true":
        control.click()


def open_maker(page, key: str):
    """The ways and connections of one maker: under its row, or under the phrase when the
    phrase speaks of that maker (More)."""
    row = page.locator(f"[data-testid=maker-row][data-maker='{key}']")
    more = page.locator(f"[data-testid=answers-now][data-of='{key}'] [data-testid=answers-manage]")
    expand(row.or_(more))


def show_provider(page, label: str):
    """A custom provider has a row of its own, or is the one the phrase speaks of."""
    more = page.locator("[data-testid=answers-now]").filter(has_text=label).locator("[data-testid=answers-manage]")
    row = page.locator("[data-testid=maker-row]").filter(has=page.get_by_text(label, exact=True))
    expand(more.or_(row))
    return provider_row(page, label)


def open_add(page, preset: str):
    """Add provider: the maker's row, then its way; a maker with one way opens its sheet at once."""
    button = page.locator(f"[data-testid=add-preset][data-preset={preset}]")
    if not button.is_visible():
        open_maker(page, MAKER_OF[preset])
    button.click()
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
    """Waits for the sheet to close itself after a passed test; returns the provider's row."""
    page.locator("[data-testid=provider-form]").wait_for(state="hidden", timeout=T)
    row = show_provider(page, label)
    row.wait_for(timeout=T)
    return row


def open_advanced(page):
    """The folded part of the panel: slots, skills, cost meter."""
    box = page.locator("[data-testid=models-advanced]")
    if box.get_attribute("open") is None:
        box.locator("summary").click()

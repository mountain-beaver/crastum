"""Helpers of the `mvp2` suite. Selectors are `data-testid`s; a visible text is asserted
only where the text itself is what the learner needs (a language, a verdict)."""

from __future__ import annotations

from pathlib import Path

import pytest
from models_support import connected, fill_provider, settle
from support import BROWSERS, horizontal_overflow
from support import goto as load
from tutor_conftest import Host, open_desktop

ALL = [pytest.param(b, id=b) for b in BROWSERS]
VIEWPORTS = [pytest.param((393, 852), id="393"), pytest.param((1440, 900), id="1440")]
T = 20000  # ms: host and model round trips in slow engines

__all__ = ["ALL", "T", "VIEWPORTS", "connect_model", "goto", "open_desktop", "restart", "settle", "shot", "wait_done"]


def goto(page, route: str):
    """Loads a route once no host call is in flight (see tutor/ipc_shim.js)."""
    settle(page)
    load(page, page.url.split("?")[0].rstrip("/"), route)


def connect_model(page, model, *, label: str = "Fixture model"):
    """Settings > Models: the fixture model as a custom provider, as a learner adds it."""
    goto(page, "settings/models")
    fill_provider(page, label=label, endpoint=model.endpoint, key=None)
    return connected(page, label)


def wait_done(page, *, count: int = 1):
    """The last finished reply of a model, once there are `count` of them."""
    done = page.locator("[data-testid=tutor-reply][data-source=model][data-state=done]")
    done.nth(count - 1).wait_for(timeout=T)
    return done.last


def restart(ctx, host: Host, host_factory) -> Host:
    """Closes the window and the app, then starts the app again on the same data."""
    settle(ctx.pages[0])
    ctx.close()
    host.stop()
    return host_factory()


def shot(page, run_dir: Path, name: str):
    """A screenshot for the acceptance, with the check that nothing sticks out sideways."""
    page.screenshot(path=run_dir / f"{name}.png")
    assert horizontal_overflow(page) == [], f"{name}: content sticks out of the window"

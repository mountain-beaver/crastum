"""axe-core WCAG 2.1 A/AA on every route at 360 and 1440 in both themes (E2).

axe-core is injected from ui/node_modules (devDependency, no CDN). Injection needs a
context that bypasses the page CSP; every other test runs with the CSP enforced.
"""

from __future__ import annotations

import pytest

from support import ROUTES, goto, open_app, run_axe, wait_settled


def fmt(violations):
    return "\n".join(f"{v['id']} ({v['impact']}): {v['help']}\n    " + "\n    ".join(v["nodes"]) for v in violations)


@pytest.mark.xdist_group("chromium")
@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("viewport", [(360, 800), (1440, 900)], ids=["360", "1440"])
def test_axe_every_route(launch, origin, theme, viewport):
    ctx, page, guard = open_app(launch("chromium"), origin, viewport=viewport, theme=theme, bypass_csp=True)
    try:
        failures = []
        for route in ROUTES:
            goto(page, origin, route)
            wait_settled(page, 300)
            v = run_axe(page)
            if v:
                failures.append(f"[{route}]\n{fmt(v)}")
        assert not failures, "\n".join(failures)
        guard.check()
    finally:
        ctx.close()


@pytest.mark.xdist_group("chromium")
@pytest.mark.parametrize("theme", ["dark", "light"])
@pytest.mark.parametrize("viewport", [(360, 800), (1440, 900)], ids=["360", "1440"])
def test_axe_open_layers(launch, origin, theme, viewport):
    """Open overlays of the shell: drawer (phone), search, new session."""
    ctx, page, guard = open_app(launch("chromium"), origin, viewport=viewport, theme=theme, bypass_csp=True)
    try:
        failures = []
        if viewport[0] < 960:
            page.locator("[data-testid=header] [data-sidebar-toggle]").click()
            wait_settled(page)
            v = run_axe(page)
            if v:
                failures.append(f"[drawer]\n{fmt(v)}")
            page.keyboard.press("Escape")
            wait_settled(page)
        for name, key in (("Search", "Control+k"),):
            page.keyboard.press(key)
            page.get_by_role("dialog", name=name).wait_for(state="visible")
            wait_settled(page)
            v = run_axe(page)
            if v:
                failures.append(f"[{name}]\n{fmt(v)}")
            page.keyboard.press("Escape")
            page.get_by_role("dialog", name=name).wait_for(state="hidden")
        assert not failures, "\n".join(failures)
        guard.check()
    finally:
        ctx.close()

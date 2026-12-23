"""Shared helpers for the D2 browser suite (docs/ui-architecture.md, "Browser tests").

Every page opened through `open_app` is guarded: uncaught page errors, console errors
(including CSP violations) and requests that leave the local origin are recorded and
fail the test in `Guard.check()`.
"""

from __future__ import annotations

import functools
import http.server
import json
import os
import socketserver
import threading
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
# CRASTUM_UI_DIST: a build in another folder, so that a run does not depend on the shared one.
DIST = Path(os.environ.get("CRASTUM_UI_DIST") or ROOT / "ui" / "dist").resolve()
AXE = ROOT / "ui" / "node_modules" / "axe-core" / "axe.min.js"

BROWSERS = ("chromium", "firefox", "webkit")

# The seven viewports of reference/VERIFICATION.md.
VIEWPORTS = (
    (320, 640),
    (360, 800),
    (393, 873),
    (640, 360),
    (768, 1024),
    (1280, 720),
    (1440, 900),
)

# Breakpoints (ui/src/lib/design/tokens.css and the shell).
DRAWER_MAX = 959  # below 960 px the sidebar is a drawer
LANDSCAPE_PHONE_MAX_HEIGHT = 480  # compact 40 px header

# Every route of the shell with its page heading (h1). The lesson heading is the thread title.
LESSON_TITLE = "Sine and the unit circle"
ROUTES = {
    "lesson": LESSON_TITLE,
    "start": "What do you want to understand?",
    "plan/map": "Plan & Map",
    "plan/route": "Plan & Map",
    "plan/confidence": "Plan & Map",
    "practice/review": "Review",
    "practice/training": "Practice by topic",
    "practice/results": "Past results",
    "lab/sine": "Models",
    "lab/ohm": "Models",
    "lab/solids": "Models",
    "library/sources": "Library",
    "library/notes": "Library",
    "library/imported": "Library",
    "skills/0": "Skills",
    "skills/1": "Skills",
    "skills/2": "Skills",
    "skills/3": "Skills",
    "skills/4": "Skills",
    "settings/interface": "Appearance & Language",
    "settings/models": "AI & Tutor",
    "settings/data": "Data & Sync",
    "settings/privacy": "Privacy & About",
    "settings/advanced": "Advanced",
}

# Theme backgrounds of the content area (tokens.css: --bg).
THEME_BG = {"dark": "rgb(18, 19, 22)", "light": "rgb(252, 252, 253)"}
THEME_KEY = "atlas.demo.theme"


class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm",
        ".js": "text/javascript",
        ".mjs": "text/javascript",
        ".woff2": "font/woff2",
    }

    def log_message(self, fmt, *args):
        pass


def serve(directory: Path):
    handler = functools.partial(Handler, directory=str(directory))
    httpd = socketserver.ThreadingTCPServer(("127.0.0.1", 0), handler)
    httpd.daemon_threads = True
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    return httpd, f"http://127.0.0.1:{httpd.server_address[1]}"


@dataclass
class Guard:
    origin: str
    problems: list[str] = field(default_factory=list)
    external: list[str] = field(default_factory=list)
    console: bool = True

    def attach(self, page):
        def route(r):
            url = r.request.url
            if url == self.origin or url.startswith(self.origin + "/") or url.startswith("data:"):
                r.continue_()
            else:
                self.external.append(url)
                r.abort()

        page.route("**/*", route)
        page.on("pageerror", lambda e: self.problems.append(f"pageerror: {e}"))
        page.on(
            "console",
            lambda m: self.problems.append(f"console.{m.type}: {m.text}")
            if m.type == "error" and self.console
            else None,
        )

    def check(self, where: str = ""):
        issues = list(self.problems)
        if self.external:
            issues.append(f"external requests: {self.external}")
        self.problems.clear()
        self.external.clear()
        assert not issues, f"{where}: " + "; ".join(issues)


# The browser store of the D2 starting state (conftest.make_seed), set once per worker.
SEED: str | None = None
STORE_KEY = "atlas.store"


def seed_script(seed: str | None = None) -> str:
    """Init script: the starting state goes into the browser store unless the page has one."""
    data = seed if seed is not None else SEED
    return (
        f"try{{if(localStorage.getItem({json.dumps(STORE_KEY)})===null)"
        f"localStorage.setItem({json.dumps(STORE_KEY)},{json.dumps(data)})}}catch(e){{}}"
    )


def open_app(browser, origin, *, viewport=(1440, 900), route=None, theme=None, reduced_motion="no-preference",
             color_scheme="dark", touch=False, bypass_csp=False, init_script=None, seeded=True):
    """New context + page with the app loaded at `route`. Returns (context, page, guard).
    `seeded`: start from the D2 starting state (real data, see conftest.make_seed)."""
    ctx = browser.new_context(
        viewport={"width": viewport[0], "height": viewport[1]},
        reduced_motion=reduced_motion,
        color_scheme=color_scheme,
        has_touch=touch,
        is_mobile=touch and browser.browser_type.name != "firefox",
        bypass_csp=bypass_csp,
    )
    if seeded and SEED is not None:
        ctx.add_init_script(seed_script())
    if theme is not None:
        ctx.add_init_script(f"try{{localStorage.setItem({json.dumps(THEME_KEY)},{json.dumps(theme)})}}catch(e){{}}")
    if init_script:
        ctx.add_init_script(init_script)
    page = ctx.new_page()
    guard = Guard(origin)
    guard.attach(page)
    goto(page, origin, route)
    return ctx, page, guard


def goto(page, origin, route="lesson"):
    """Opens a route; the suites' default is the lesson (the app itself opens on Start)."""
    route = route or "lesson"
    url = f"{origin}/?route={route}"
    page.goto(url, wait_until="load")
    page.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=15000)
    if "/" in route or route == "lesson":
        page.wait_for_function(
            "r => document.querySelector('[data-testid=shell]').dataset.route === r", arg=route, timeout=5000
        )


def current_route(page) -> str:
    return page.get_attribute("[data-testid=shell]", "data-route")


def wait_settled(page, ms=450):
    """Waits for the slowest token animation (slow 260 ms, spring 260 ms) to finish."""
    page.wait_for_timeout(ms)


def active(page) -> dict:
    return page.evaluate(
        """() => { const e = document.activeElement; if (!e) return {};
        return { tag: e.tagName.toLowerCase(), text: (e.innerText || '').trim(), id: e.id,
          role: e.getAttribute('role'), label: e.getAttribute('aria-label'),
          testid: e.dataset ? e.dataset.testid || '' : '',
          inSidebar: !!e.closest('[data-testid=sidebar]'), inDialog: !!e.closest('dialog[open]'),
          heading: e.matches('h1[data-page-heading]') } }"""
    )


def visible_toggles(page) -> int:
    return page.evaluate(
        """() => [...document.querySelectorAll('[data-sidebar-toggle]')].filter(e => {
          const r = e.getBoundingClientRect(); const s = getComputedStyle(e);
          return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none'
            && r.right > 0 && r.left < innerWidth && !e.closest('[inert]') }).length"""
    )


def horizontal_overflow(page) -> list[str]:
    """Document-level overflow plus any visible element that sticks out of the viewport
    without being inside a horizontally scrolling or clipping container."""
    return page.evaluate(
        """() => {
          const out = [];
          const de = document.documentElement;
          if (de.scrollWidth > de.clientWidth + 1) out.push(`document ${de.scrollWidth} > ${de.clientWidth}`);
          const vw = de.clientWidth;
          for (const el of document.querySelectorAll('body *')) {
            const r = el.getBoundingClientRect();
            if (r.width === 0 || r.height === 0 || r.right <= vw + 1) continue;
            const s = getComputedStyle(el);
            if (s.visibility === 'hidden' || s.position === 'fixed') continue;
            let clipped = false;
            for (let p = el.parentElement; p && p !== document.body; p = p.parentElement) {
              const ps = getComputedStyle(p);
              if (ps.overflowX !== 'visible' || ps.position === 'fixed' || p.hasAttribute('inert')) { clipped = true; break; }
            }
            if (!clipped) out.push(`${el.tagName.toLowerCase()}.${el.className} right=${Math.round(r.right)} > ${vw}`);
            if (out.length > 5) break;
          }
          return out;
        }"""
    )


def run_axe(page, context_selector=None) -> list[dict]:
    # The source is evaluated by the driver, not added as a script element: that works under
    # the app's own Content-Security-Policy, so contexts need no `bypass_csp` for axe.
    if not page.evaluate("typeof window.axe === 'object'"):
        page.evaluate(AXE.read_text(encoding="utf-8"))
    return page.evaluate(
        """async (sel) => {
          // Colour checks read the computed style: a transition still running (WebKit after a
          // focus or verdict change) reports an in-between colour, so let animations settle.
          await Promise.all(document.getAnimations()
            .filter(a => a.effect?.getComputedTiming().iterations !== Infinity)
            .map(a => a.finished.catch(() => {})));
          const r = await axe.run(sel ? document.querySelector(sel) : document, {
            runOnly: { type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'] },
            resultTypes: ['violations'],
          });
          return r.violations.map(v => ({ id: v.id, impact: v.impact, help: v.help,
            nodes: v.nodes.slice(0, 4).map(n => n.target.join(' ') + ' :: ' + n.failureSummary) }));
        }""",
        context_selector,
    )


def shot(page, path: Path, guard: Guard | None = None):
    """Screenshot without counting the screenshotter's own CSP-refused style as a page error."""
    path.parent.mkdir(parents=True, exist_ok=True)
    if guard:
        guard.console = False
    page.screenshot(path=str(path), caret="initial", animations="disabled")
    if guard:
        guard.console = True


# Notes written into the seeded starting state (the D2 library samples, now real notes).
SEED_NOTES = {
    "sine": "sin θ is the height of the point on the unit circle: 0 at 0°, 1 at 90°, 0 at 180°, −1 at 270°.",
    "parabola": "In y = (x − h)² + k the vertex is at (h, k). A positive h moves the graph to the right.",
    "ohm": "I = U / R. With R = 4 Ω, 12 V gives 3 A. Double the voltage and the current doubles.",
}

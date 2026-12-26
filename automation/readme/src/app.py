"""Serves out/readme/dist on a free loopback port and drives the real web app for the pictures."""
import http.server, os, threading, functools, datetime as dt, contextlib
from pathlib import Path
from playwright.sync_api import sync_playwright
ROOT = Path(__file__).resolve().parent.parent
LANG = os.environ.get("README_LANG", "")                # set by shoot.py; empty: the first round (a, b, c)
RAW = ROOT / "raw" / f"d-{LANG}" if LANG else ROOT / "raw"
DIST = Path(os.environ.get("README_DIST", ROOT / "dist"))

class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a): pass

@contextlib.contextmanager
def app():
    s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=str(DIST)))
    threading.Thread(target=s.serve_forever, daemon=True).start()
    with sync_playwright() as p:
        b = p.chromium.launch()
        try: yield b, f"http://127.0.0.1:{s.server_port}"
        finally: b.close(); s.shutdown()

TODAY = dt.datetime(2026, 12, 23, 19, 12)

class Learner:
    """One browser profile; `day` moves its clock."""
    def __init__(self, b, origin, w=1280, h=800, theme="dark", at=TODAY, scale=2, touch=False):
        self.o = origin; self.at = at; self.errors = []
        self.ctx = b.new_context(viewport=dict(width=w, height=h), device_scale_factor=scale, color_scheme=theme,
                                 locale="en-GB", timezone_id="Europe/Berlin", reduced_motion="reduce", has_touch=touch)
        self.ctx.add_init_script(f"try{{localStorage.setItem('atlas.demo.theme','{theme}')}}catch{{}}")
        # The interface follows the language of the system. The work is done in English (the scripts
        # know the English labels); `speak` switches the system before the pictures are taken.
        self.ctx.add_init_script("{const s=()=>localStorage.getItem('shot.lang')||'en-GB';Object.defineProperty(navigator,'language',{get:s});Object.defineProperty(navigator,'languages',{get:()=>[s()]})}")
        self.p = self.ctx.new_page(); self.p.clock.install(time=at)
        self.p.on("pageerror", lambda e: self.errors.append(str(e)))
        self.p.on("console", lambda m: m.type == "error" and self.errors.append(m.text))
        self.theme = theme
    def go(self, route, wait=900):
        self.p.goto(f"{self.o}/?route={route}"); self.p.wait_for_selector("[data-testid=shell][data-ready=true]", timeout=15000)
        self.tick(wait)
    def speak(self, lang):
        self.p.evaluate("l=>localStorage.setItem('shot.lang',l)", dict(en="en-GB").get(lang, lang))
    def tick(self, ms=600):
        self.p.wait_for_timeout(ms)
    def day(self, days=1, hour=8, minute=5):
        self.at = (self.at + dt.timedelta(days=days)).replace(hour=hour, minute=minute)
        self.p.clock.set_system_time(self.at)
    def shot(self, name, sel=None, **k):
        (self.p.locator(sel).first if sel else self.p).screenshot(path=str(RAW / f"{name}.png"), **k)

#!/usr/bin/env python3
"""web_counts.py <web dist>: load independent counts of the UI in headless Chromium.
Prints one JSON object: nodes, layouts, style recalcs, DOM mutations, title and storage writes, paints."""
import functools
import http.server
import json
import sys
import threading

from playwright.sync_api import sync_playwright

READY = "[data-testid=shell][data-ready=true]"
HOOK = """(()=>{const c=window.__speed={title:0,storage:0,mutations:0};
const d=Object.getOwnPropertyDescriptor(Document.prototype,'title');
Object.defineProperty(Document.prototype,'title',{configurable:true,get:d.get,set(v){c.title++;d.set.call(this,v)}});
const wrap=(o,k)=>{const f=o&&o[k];if(f)o[k]=function(...a){c.storage++;return f.apply(this,a)}};
wrap(Storage.prototype,'setItem');wrap(window.IDBObjectStore&&IDBObjectStore.prototype,'put');
new MutationObserver(l=>{c.mutations+=l.length}).observe(document,{subtree:true,childList:true,attributes:true,characterData:true});})()"""
FRAMES = "new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))"
SLIDE = """async n=>{const s=document.querySelector('[data-testid=scene-slider]');
const set=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set;
for(let i=1;i<=n;i++){set.call(s,String((i*7)%360));s.dispatchEvent(new Event('input',{bubbles:true}));await """ + FRAMES + """}}"""
SCROLL = """async n=>{const e=[...document.querySelectorAll('*')].filter(e=>e.scrollHeight>e.clientHeight+80&&/auto|scroll/.test(getComputedStyle(e).overflowY))
.sort((a,b)=>b.clientWidth*b.clientHeight-a.clientWidth*a.clientHeight)[0];if(!e)throw Error('nothing to scroll');
for(let i=1;i<=n;i++){e.scrollTop=i*16;await """ + FRAMES + """}}"""


class Quiet(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".wasm": "application/wasm", ".js": "text/javascript"}

    def log_message(self, *a):
        pass


def serve(dist):
    httpd = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=dist))
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    return f"http://127.0.0.1:{httpd.server_address[1]}"


class Page:
    def __init__(self, browser, origin):
        ctx = browser.new_context(viewport={"width": 1440, "height": 900}, color_scheme="dark",
                                  reduced_motion="reduce")  # the start screen redraws every frame otherwise
        ctx.add_init_script(HOOK)
        self.page = ctx.new_page()
        self.requests = 0
        self.page.on("request", lambda _: setattr(self, "requests", self.requests + 1))
        self.cdp = ctx.new_cdp_session(self.page)
        self.cdp.send("Performance.enable")
        self.page.goto(f"{origin}/?route=start", wait_until="load")

    def snapshot(self):
        m = {x["name"]: x["value"] for x in self.cdp.send("Performance.getMetrics")["metrics"]}
        c = self.page.evaluate("({...window.__speed})")
        return {"layouts": m["LayoutCount"], "style_recalcs": m["RecalcStyleCount"], **c}

    def quiet(self, ms=800):
        """Waits until the page stops changing, so that a late part of one step is not counted in the next."""
        self.page.wait_for_function(
            "ms=>{const w=window.__quiet||={n:-1,t:0},n=window.__speed.mutations,now=performance.now();"
            "if(n!==w.n){w.n=n;w.t=now}return now-w.t>ms}", arg=ms, polling=100, timeout=30000)

    def nodes(self):
        return self.page.evaluate("document.getElementsByTagName('*').length")

    def step(self, name, out, act, keys, settle=1200):
        self.quiet()
        before = self.snapshot()
        act()
        self.page.wait_for_timeout(settle)
        after = self.snapshot()
        for k in keys:
            out[f"web.{name}.{k}"] = int(after[k] - before[k])


def start(p, out):
    p.page.wait_for_selector(READY, timeout=20000)
    p.page.wait_for_timeout(2000)
    p.quiet(1500)
    s = p.snapshot()
    out.update({f"web.start.{k}": int(s[k]) for k in ("layouts", "style_recalcs", "mutations", "storage")})
    out["web.start.nodes"] = p.nodes()
    out["web.start.requests"] = p.requests
    p.step("idle1s", out, lambda: None, ("layouts", "mutations"), 1000)


def settings(p, out):
    work = ("layouts", "style_recalcs", "mutations")
    p.step("settings_open", out, lambda: p.page.click("[data-testid=nav-settings]"), work)
    out["web.settings_open.nodes"] = p.nodes()


def scroll(p, out):
    """The lesson is the screen that scrolls at this size."""
    p.step("lesson_scroll", out, lambda: p.page.evaluate(SCROLL, 30), ("layouts", "style_recalcs", "mutations"), 300)


def lesson(p, out):
    def open_sine():
        p.page.keyboard.press("Control+k")
        p.page.locator("dialog[open] input").first.fill("Sine")
        p.page.locator("[data-testid=search-result]").first.click()
        p.page.wait_for_selector("[data-testid=scene-slider]", timeout=15000)

    p.step("lesson_open", out, open_sine, ("layouts", "style_recalcs", "mutations", "storage"), 1500)
    out["web.lesson_open.nodes"] = p.nodes()


def slider(p, out, steps=60):
    p.quiet()
    titles = p.snapshot()["title"]
    keys = ("layouts", "style_recalcs", "mutations", "title", "storage")
    p.step("slider60", out, lambda: p.page.evaluate(SLIDE, steps), keys, 0)
    titles += out["web.slider60.title"]
    p.page.wait_for_timeout(1200)
    out["web.slider_rest.title"] = p.snapshot()["title"] - titles


def paints(browser, p, out, steps=30):
    """Paint events of a second, traced drag: what a step costs the renderer."""
    browser.start_tracing(page=p.page, categories=["devtools.timeline"])
    p.page.evaluate(SLIDE, steps)
    p.page.wait_for_timeout(200)
    events = json.loads(browser.stop_tracing())["traceEvents"]
    out["web.slider30.paints"] = sum(e["name"] == "Paint" for e in events)
    out["web.slider30.layout_events"] = sum(e["name"] == "Layout" for e in events)


def measure(dist):
    out = {}
    with sync_playwright() as pw:
        browser = pw.chromium.launch(args=["--disable-gpu"])
        p = Page(browser, serve(dist))
        start(p, out)
        settings(p, out)
        lesson(p, out)
        slider(p, out)
        paints(browser, p, out)
        scroll(p, out)
        browser.close()
    return out


if __name__ == "__main__":
    print(json.dumps(measure(sys.argv[1])))

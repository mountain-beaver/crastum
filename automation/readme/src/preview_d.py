"""Looks at d/gh-<lang>.html as a reader does and writes d/shots/. ./sh python preview_d.py en ru"""
import sys; from pathlib import Path; from playwright.sync_api import sync_playwright
R = Path(__file__).resolve().parent.parent; OUT = R / "d/shots"; OUT.mkdir(parents=True, exist_ok=True); bad = 0
# width of the text column: the page of a file (1012), the front page of the repository in a 1280 px window (about 830), a phone
VIEWS = (("desktop", 1012, 900, 1.5, None), ("phone", 390, 844, 2, None), ("first-1280", 1280, 800, 1, 894), ("first-390", 390, 844, 2, None))
with sync_playwright() as p:
    b = p.chromium.launch()
    for l in sys.argv[1:] or ["en", "ru"]:
        for t in ("dark", "light"):
            for n, w, h, s, col in VIEWS:
                g = b.new_page(viewport=dict(width=w, height=h), device_scale_factor=s, reduced_motion="reduce"); err = []
                g.on("console", lambda m: m.type == "error" and err.append(m.text)); g.on("pageerror", lambda e: err.append(str(e)))
                g.goto(f"file://{R}/d/gh-{l}.html?theme={t}")
                if col: g.add_style_tag(content=f"body{{max-width:{col}px!important}}")
                g.wait_for_timeout(500)
                if n.startswith("first"): g.screenshot(path=str(OUT / f"{l}-{n}-{t}.png")); g.close(); continue
                H = g.evaluate("document.documentElement.scrollHeight")
                for y in range(0, H, 700): g.evaluate("y=>scrollTo(0,y)", y); g.wait_for_timeout(50)
                g.evaluate("scrollTo(0,0)"); q = g.evaluate("""()=>({over:document.documentElement.scrollWidth-innerWidth,broken:[...document.images].filter(i=>!i.naturalWidth).length,noalt:[...document.images].filter(i=>!i.alt).length,
                    dead:[...document.querySelectorAll('a[href^="#"]')].map(a=>decodeURIComponent(a.getAttribute('href').slice(1))).filter(i=>!document.getElementById(i))})""")
                g.screenshot(path=str(OUT / f"{l}-{n}-{t}.png"), full_page=True)
                g.evaluate("document.querySelectorAll('details').forEach(d=>d.open=true)"); g.wait_for_timeout(200); q["overOpen"] = g.evaluate("document.documentElement.scrollWidth-innerWidth")
                fail = q["over"] > 0 or q["overOpen"] > 0 or q["broken"] or q["noalt"] or q["dead"] or err; bad += bool(fail)
                print("BAD" if fail else "ok ", l, t, n, "height", H, q, err); g.close()
    b.close()
sys.exit(bad)

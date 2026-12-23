"""python render.py <work folder> <dark|light> <part> <parts>: a share of the frames of hero.html.
python render.py <work folder> social: the card for shared links, from social.html."""
import pathlib
import sys

from playwright.sync_api import sync_playwright

work = pathlib.Path(sys.argv[1]).resolve()
if sys.argv[2] == "social":
    with sync_playwright() as p:
        browser = p.chromium.launch()
        page = browser.new_page(viewport={"width": 1280, "height": 640})
        page.goto(f"file://{work}/social.html")
        page.evaluate("document.fonts.ready.then(() => Promise.all([...document.images].map(i => i.decode())))")
        page.screenshot(path=work / "social-preview.png")
        browser.close()
    sys.exit()

theme, part, parts = sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
FPS = 25
out = work / "film" / theme
out.mkdir(parents=True, exist_ok=True)
with sync_playwright() as p:
    browser = p.chromium.launch()
    page = browser.new_context(viewport={"width": 740, "height": 540}, device_scale_factor=1.8).new_page()
    page.goto(f"file://{work}/hero.html?t={theme}")
    page.evaluate("ready")
    for i in range(part, int(page.evaluate("DUR") * FPS), parts):
        page.evaluate("t => draw(t)", i / FPS)
        page.screenshot(path=out / f"{i:04d}.png", omit_background=True)
    browser.close()

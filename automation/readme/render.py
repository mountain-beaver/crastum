"""python render.py <work folder>: the card for shared links, from social.html."""
import pathlib
import sys

from playwright.sync_api import sync_playwright

work = pathlib.Path(sys.argv[1]).resolve()
with sync_playwright() as p:
    browser = p.chromium.launch()
    page = browser.new_page(viewport={"width": 1280, "height": 640})
    page.goto(f"file://{work}/social.html")
    page.evaluate("document.fonts.ready.then(() => Promise.all([...document.images].map(i => i.decode())))")
    page.screenshot(path=work / "social-preview.png")
    browser.close()

"""The conversation in the README: the real desktop interface and host, a model on this computer that
answers with the sample text of text/<lang>.json. Run by shoot.py. Not a claim about any provider."""
import json, os, pytest
from pathlib import Path
from mvp2_support import connect_model, goto, open_desktop, settle, wait_done
from test_ask import start_topic
from test_look import set_theme
LANG = os.environ["README_LANG"]; SRC = Path(__file__).resolve().parents[1]
RAW = SRC.parent / "raw" / f"d-{LANG}"
T = json.loads((SRC / f"text/{LANG}.json").read_text())["chat"]
REPLY = "\n".join([T["before"], "", r"$$\hl{2}{d} = \frac{\hl{1}{v}^2}{2a}$$", "", T["after"], "",
 "```atlas-visual", json.dumps({"kind": "function_plot", "title": T["graph"], "expr": "x^2/207", "x": [0, 130], "y": [0, 80], "link": 2}, ensure_ascii=False), "```"])

@pytest.mark.parametrize("theme", ["dark", "light"])
def test_chat(launch, host, open_model, theme):
    b = launch("chromium"); new = b.new_context
    def scaled(**k): k["device_scale_factor"] = 2; k["viewport"] = {"width": 940, "height": 900}; return new(**k)
    b.new_context = scaled
    try: ctx, page, _ = open_desktop(b, host)
    finally: b.new_context = new
    connect_model(page, open_model, label=T["model"])
    goto(page, "settings/interface"); set_theme(page, theme); settle(page)
    ctx.add_init_script("{const l=%s;Object.defineProperty(navigator,'language',{get:()=>l});Object.defineProperty(navigator,'languages',{get:()=>[l]})}" % json.dumps({"en": "en-GB"}.get(LANG, LANG)))
    page.reload(); settle(page)
    open_model.script({"text": REPLY, "chunks": 6})
    start_topic(page, T["question"]); wait_done(page); page.wait_for_timeout(1200)
    for w, name in ((940, "chat"), (390, "chat-phone")):
        page.set_viewport_size({"width": w, "height": 1200}); page.wait_for_timeout(600)
        page.locator("[data-testid=sent-message]").first.evaluate("e=>e.scrollIntoView({block:'start'})"); page.wait_for_timeout(400)
        page.screenshot(path=str(RAW / f"{name}-{theme}.png")); b2 = page.locator("[data-testid=plot-card]").first.bounding_box()
        f = RAW / "points.json"; pts = json.loads(f.read_text()) if f.exists() else {}
        pts[name] = b2["y"] + b2["height"]; f.write_text(json.dumps(pts, indent=1))
    ctx.close()

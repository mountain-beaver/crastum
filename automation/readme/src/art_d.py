"""The pictures of README d in one language: raw/d-<lang>/*.png and text/<lang>.json -> d/assets/<lang>/.
   Every line of text is measured; a translation that does not fit stops the build and says by how much."""
import os, sys
os.environ["README_ONLY_LIB"] = "1"
from art import *
from pathlib import Path
P = json.loads((SHOTS / "points.json").read_text()); OUT = R / "d/assets" / LANG

def keep(name, s):
    if "--check" in sys.argv: return
    OUT.mkdir(parents=True, exist_ok=True); (OUT / f"{name}.svg").write_text(s)
def fit(t, text, sizes, room, w, tr=0, what=""):
    """The largest of the sizes at which the text fits."""
    for z in sizes:
        if t.width(text, z, w, tr) <= room: return z
    raise SystemExit(f"{LANG}: {what or text!r} is {t.width(text, sizes[-1], w, tr):.0f} px wide at {sizes[-1]} px, there is room for {room:.0f}")

def plates(t, th):
    c = C[th]; one, two = T["b_line"]; label = f"{T['brand']}. {one} {two}"
    # wide: the name, and the promise at the right on its baseline
    end = 136 + t.width(T["brand"], 132, 600, -.055); room = 940 - end - 34
    z = min(fit(t, one, range(21, 15, -1), room, 500, -.01), fit(t, two, range(21, 15, -1), room, 600, -.01))
    b = mark(-14, -8, 150, c["ink"]) + t(136, 110, T["brand"], 132, c["ink"], 600, tr=-.055)
    b += t(940, 110 - z * 1.38, one, z, c["muted"], 500, "end", -.01) + t(940, 110, two, z, c["ink"], 600, "end", -.01)
    keep(f"title-{th}", svg(940, 142, b, label))
    z = min(fit(t, one, range(20, 14, -1), 360, 500, -.01), fit(t, two, range(20, 14, -1), 360, 600, -.01))
    b = mark(-6, -3, 66, c["ink"]) + t(60, 49, T["brand"], 62, c["ink"], 600, tr=-.05) + t(0, 96, one, z, c["muted"], 500, tr=-.01) + t(0, 96 + z * 1.32, two, z, c["ink"], 600, tr=-.01)
    keep(f"title-phone-{th}", svg(360, 132, f'<path fill="{PAGE[th]}" d="M0 0H360V132H0z"/>' + b, label))
    room = 346                                           # both buttons stand in one row of a phone
    for z in (17, 16, 15, 14):
        ws = {k: round(t.width(T[k], z, 600, -.01) + 2 * (z + 3)) for k in ("demo", "download")}
        if sum(ws.values()) <= room: break
    else: raise SystemExit(f"{LANG}: the two buttons are {sum(ws.values())} px wide, there is room for {room}")
    for k, solid in (("demo", 1), ("download", 0)):
        w = ws[k]; r = f'<rect width="{w}" height="46" rx="10" fill="{c["btn"]}"/>' if solid else f'<rect x="1" y="1" width="{w-2}" height="44" rx="9" fill="none" stroke="{c["muted"]}" stroke-width="1.5"/>'
        keep(f"{k}-{th}", svg(w, 46, r + t(w / 2, 29, T[k], z, c["btnt"] if solid else c["ink"], 600, "middle", -.01), T[k]))

SIZE = {}
def words(t):
    """Places where the browser sets the text into a raster picture, and the dates of the strip."""
    for tag, sizes, room in (("", range(23, 18, -1), 526), ("-phone", range(18, 14, -1), 386)):
        SIZE["pair" + tag] = min(fit(t, T[k][0] + "  " + T[k][1], sizes, room, 600, -.01, k + tag) for k in ("a_left", "a_right"))
    for i, (d, g) in enumerate(T["strip"]): fit(t, d, (19,), 92 if i else 86, 600, -.01, "strip"); fit(t, g, (16,), 98 if i else 86, 500, 0, "strip")

def cut(raw, x, y, w, h, cy=0, k=1.0, edge="", r=14): return shot(raw, x, y, w, h, 0, cy, k, edge, r)

def screens(s, th):
    c = C[th]; e = c["edge"]; ed, el = "rgba(255,255,255,.17)", "rgba(0,0,0,.15)"
    lab = lambda x, y, L, sz, acc=c["ink"]: f'<div class=a style="left:{x}px;top:{y}px;font:600 {sz}px/1.3 G;letter-spacing:-.01em;color:{c["muted"]};white-space:nowrap"><b style="color:{acc};font-weight:600">{L[0]}</b>&ensp;{L[1]}</div>'
    def put(name, w, h, body): s("d", f"{LANG}/{name}-{th}", w, round(h), body)
    # the evening and the morning
    h = P["pair-desk"]["h"] - 2; z = SIZE["pair"]; zp = SIZE["pair-phone"]
    put("pair", 1084, h + 44, lab(2, 0, T["a_left"], z) + lab(556, 0, T["a_right"], z, c["sun"]) + cut("miss-desk-dark", 0, 44, 530, h, edge=ed) + cut("next-desk-light", 554, 44, 530, h, edge=el))
    q = P["pair-phone"]; k = 390 / q["w"]; h1 = (q["h"] - 52) * k - 2; top = q["top"] - 6; h2 = (q["end"] - top + 18) * k
    put("pair-phone", 390, 34 + h1 + 28 + 34 + h2, f'<div class=a style="inset:0;background:{PAGE[th]}"></div>' + lab(1, 0, T["a_left"], zp) + cut("miss-phone-dark", 0, 34, 390, h1, 52, k, ed) + lab(1, h1 + 62, T["a_right"], zp, c["sun"]) + cut("next-phone-light", 0, h1 + 96, 390, h2, top, k, el))
    # rooms of the app, cut under the last whole thing
    for name, tag, w, cy, pad in (("chat", "chat", 940, 52, 9), ("chat-phone", "chat-phone", 390, 56, 14), ("plan", "plan-desk", 900, 48, 20), ("plan-phone", "plan-phone", 390, 48, 14), ("folder", "folder-desk", 900, P["folder-desk-top"] - 26, 17), ("folder-phone", "folder-phone", 390, P["folder-phone-top"] - 22, 18)):
        h = P[tag] + pad - cy; put(name, w, h, cut(f"{tag}-{th}", 0, 0, w, h, cy, edge=e))
    m = lambda n, x, y, w, h, cx, cy, k: shot(f"model-{n}-{th}", x, y, w, h, cx, cy, k, e, 12)
    g = 12; w4 = 226; h4 = 136; row1 = [("derivative", 212, 6, .62), ("gradient", 0, 0, .62), ("parabola", 82, 120, .62), ("slope", 160, 60, .62)]; row2 = [("harmonic", 4, 0, .72), ("ohm", 110, 30, .62), ("binary-search", 0, 120, .62), ("powers-of-two", 160, 120, .62)]
    down = dict(derivative=40, gradient=12, harmonic=22, slope=20, ohm=20); down.update({"binary-search": 52, "powers-of-two": 52})   # the wide row is lower than the phone's
    b = m("sine", 0, 0, 618, 312, 0, 0, 1.166) + m("solids-page", 630, 0, 310, 312, 128, 286, 1.16)
    for j, row in enumerate((row1, row2)):
        for i, (n, cx, cy, k) in enumerate(row): b += m(n, i * (w4 + g), 324 + j * (h4 + g), w4, h4, cx, cy + down.get(n, 0), k)
    put("models", 940, 324 + 2 * h4 + g, b)
    g = 9; w3 = 124; h3 = 100; b = m("sine", 0, 0, 390, 197, 0, 0, .736)          # a phone: three in a row, the cylinder in the middle
    for i, (n, cx, cy, k) in enumerate(row1 + [("solids-page", 150, 296, .32)] + row2): b += m(n, (i % 3) * (w3 + g), 206 + (i // 3) * (h3 + g), w3, h3, cx, cy, k * (.62 if n != "solids-page" else 1.35))
    put("models-phone", 390, 206 + 3 * (h3 + g) - g, b)
    # the window with its six parts; the numbers stand where the app put the controls
    dot = lambda n, xy, dy=0: f'<div class=a style="left:{xy[0]-14}px;top:{xy[1]-14+dy}px;width:28px;height:28px;border-radius:50%;background:{c["sun"]};color:{c["bg"]};font:700 16px/28px G;text-align:center;box-shadow:0 0 0 3px {c["bg"]}">{n}</div>'
    put("window", 1180, P["window-h"], cut(f"win-{th}", 0, 0, 1180, P["window-h"], edge=e, r=16) + "".join(dot(n, q) for n, q in P["window"].items()))
    put("window-phone", 390, 892, cut(f"step-phone-{th}", 0, 0, 390, 386, edge=e) + cut(f"drawer-phone-{th}", 0, 402, 390, 490, edge=e) + dot(3, P["step"]["3"]) + dot(2, (356, 352)) + "".join(dot(n, q, 402) for n, q in P["drawer"].items()))

if __name__ == "__main__":
    with sync_playwright() as p:
        b = p.chromium.launch(); page = b.new_page(); t = Type(page); words(t)
        for th in ("dark", "light"): plates(t, th); strip(t, th, keep, 50)
        if "--check" in sys.argv: print(LANG, "all words fit"); sys.exit()
        s = Sheet(b.new_page(device_scale_factor=2), SHOTS)
        for th in ("dark", "light"): screens(s, th)
        b.close()
    big = [x for x in s.log if x[2] > 900]; print(LANG, "pictures", len(s.log), "largest", max(x[2] for x in s.log), "KB"); assert not big, big

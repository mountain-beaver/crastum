"""Builds the assets of the three READMEs from raw/ (real screens) and text/<lang>.json (all words in pictures).
   ./sh python art.py [lang]     Text becomes outlines: GitHub serves an SVG without fonts and without data: images."""
import os, sys, json, glob, base64, html
from pathlib import Path
for d in ("/nix/store/974m08p7bp3cn65kj7mi1zsp2a902cm8-python3.14-fonttools-4.63.0", "/nix/store/5jcsq83f3zay5vkaifv0y5jhn23ymm17-python3.14-brotli-1.2.1"):
    sys.path += glob.glob(d + "/lib/python*/site-packages")
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from PIL import Image
from playwright.sync_api import sync_playwright
import io
R = Path(__file__).resolve().parent.parent; RAW = R / "raw"; SHOTS = RAW
HAN = glob.glob("/nix/store/*-noto-fonts-cjk-sans-*/share/fonts/opentype/noto-cjk/NotoSansCJK-VF.otf.ttc")   # only for zh-CN
FONTS = R.parent.parent / "ui/src/assets/fonts"
LANG = os.environ.get("README_LANG") or (sys.argv[1] if len(sys.argv) > 1 else "en")
if os.environ.get("README_ONLY_LIB"): SHOTS = RAW / f"d-{os.environ.get('SHOTS_LANG') or LANG}"   # art_d.py
T = json.loads((Path(os.environ.get("README_TEXT", R / "src/text")) / f"{LANG}.json").read_text())
C = {"dark": dict(ink="#F5F5F5", text="#DEDEDE", muted="#A1A1A1", line="#323235", bg="#050506", card="#121214", mint="#3FE0C5", sun="#FFB03B", violet="#B79CFF", bad="#FF9C85", btn="#F5F5F5", btnt="#111113", edge="rgba(255,255,255,.16)"),
     "light": dict(ink="#191919", text="#262626", muted="#5E5E61", line="#DADADC", bg="#FFFFFF", card="#FAFAFA", mint="#076C60", sun="#8A4B00", violet="#6A41CF", bad="#BB3518", btn="#191919", btnt="#FFFFFF", edge="rgba(0,0,0,.16)")}
PAGE = {"dark": "#0D1117", "light": "#FFFFFF"}   # GitHub's page. Phone pictures are opaque: they follow the system theme, not the one chosen on GitHub
MARK = "M5.900 16.000A12.5 12.5 0 0 1 27.392 7.317L23.435 11.137A7 7 0 0 0 11.400 16.000ZM24.592 24.683A12.5 12.5 0 0 1 3.100 16.000L8.600 16.000A7 7 0 0 0 20.635 20.863Z"

class Type:
    """Kerned positions from the browser, outlines from the app's own font."""
    def __init__(s, page):
        s.page = page; s.cache = {}
        faces = "".join(f"@font-face{{font-family:G;src:url(data:font/woff2;base64,{base64.b64encode((FONTS/f'geist-{k}.woff2').read_bytes()).decode()});font-weight:100 900;unicode-range:{u}}}" for k, u in (("latin", "U+0000-03FF,U+1E00-22FF"), ("cyrillic", "U+0400-052F")))
        page.set_content(f"<style>{faces}</style><span id=t style='font-family:G,\"Noto Sans CJK SC\";white-space:pre;position:absolute;left:0;top:0;font-variant-ligatures:none'>aя</span>"); page.evaluate("document.fonts.ready"); page.wait_for_timeout(300)
    def font(s, w, cyr):
        k = (w, cyr)
        if k not in s.cache and cyr == "han":
            f = TTFont(HAN[0], fontNumber=next(i for i in range(20) if "SC" in TTFont(HAN[0], fontNumber=i, lazy=True)["name"].getDebugName(1)))
            s.cache[k] = (f.getGlyphSet(location={"wght": w}), f.getBestCmap(), f["head"].unitsPerEm)
        if k not in s.cache:
            f = instantiateVariableFont(TTFont(FONTS / f"geist-{'cyrillic' if cyr else 'latin'}.woff2"), {"wght": w}); s.cache[k] = (f.getGlyphSet(), f.getBestCmap(), f["head"].unitsPerEm)
        return s.cache[k]
    def xs(s, t, size, w, tr):
        return s.page.evaluate("""([t,size,w,tr])=>{const e=document.getElementById('t');e.textContent=t;e.style.fontSize=size+'px';e.style.fontWeight=w;e.style.letterSpacing=tr+'em';const n=e.firstChild,o=[];for(let i=0;i<t.length;i++){const r=document.createRange();r.setStart(n,i);r.setEnd(n,i+1);o.push(r.getBoundingClientRect().left)}o.push(e.getBoundingClientRect().width);return o}""", [t, size, w, tr])
    def width(s, t, size, w=500, tr=0): return s.xs(t, size, w, tr)[-1]
    def __call__(s, x, y, t, size, fill, w=500, anchor="start", tr=0):
        """`{words}` in t take the second colour when fill is a pair."""
        a, b = fill if isinstance(fill, tuple) else (fill, fill)
        plain = t.replace("{", "").replace("}", ""); xs = s.xs(plain, size, w, tr)
        x -= {"start": 0, "middle": xs[-1] / 2, "end": xs[-1]}[anchor]
        out = {a: [], b: []}; on = False; i = 0
        for ch in t:
            if ch in "{}": on = ch == "{"; continue
            gs, cm, em = s.font(w, "han" if ch >= "\u2e80" else "\u0400" <= ch <= "\u052f"); g = cm.get(ord(ch))
            if g is None: raise SystemExit(f"no glyph for {ch!r}")
            p = SVGPathPen(gs, ntos=lambda v: f"{v:.2f}".rstrip("0").rstrip(".")); k = size / em
            gs[g].draw(TransformPen(p, (k, 0, 0, -k, x + xs[i], y))); out[b if on else a].append(p.getCommands()); i += 1
        return "".join(f'<path fill="{c}" d="{"".join(d)}"/>' for c, d in out.items() if any(d))

def svg(w, h, body, label, style=""):
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" role="img" aria-label="{html.escape(label)}"><title>{html.escape(label)}</title>{f"<style>{style}</style>" if style else ""}{body}</svg>'
def mark(x, y, s, fill): return f'<path transform="translate({x} {y}) scale({s/32})" fill="{fill}" d="{MARK}"/>'

def save(v, name, s):
    p = R / v / "assets"; p.mkdir(parents=True, exist_ok=True); (p / f"{name}.svg").write_text(s)

def titles(t, th):
    c = C[th]; plain = lambda L: " ".join(L).replace("{", "").replace("}", "")
    for v, key, accent in (("a", "a_title", c["sun"]), ("c", "c_title", c["mint"])):
        for tag, L, W, size, lh in (("", T[key], 940, 78 if v == "a" else 72, 80), ("-phone", T[key + "_phone"], 360, 44, 47)):
            top = 40; y0 = top + size * .98 + (14 if not tag else 10)
            b = mark(-3, 0, 34, c["ink"]) + t(38, 26, T["brand"], 24, c["ink"], 600, tr=-.02)
            for i, l in enumerate(L): b += t(0, y0 + i * lh, l, size, (c["ink"], accent), 600, tr=-.045)
            w = max(t.width(l.replace("{", "").replace("}", ""), size, 600, -.045) for l in L); assert w <= W, (v, tag, w)
            save(v, f"title{tag}-{th}", svg(W, round(y0 + (len(L) - 1) * lh + size * .28), b, f"{T['brand']}. {plain(L)}"))
    # b: the name plate
    for tag, W in (("", 940), ("-phone", 360)):
        if not tag:
            b = mark(-14, -8, 150, c["ink"]) + t(136, 110, T["brand"], 132, c["ink"], 600, tr=-.055); x = 940
            b += t(x, 52, T["b_line"][0], 21, c["muted"], 500, "end", -.01) + t(x, 80, T["b_line"][1], 21, c["ink"], 600, "end", -.01); H = 142
        else:
            b = mark(-6, -3, 66, c["ink"]) + t(60, 49, T["brand"], 62, c["ink"], 600, tr=-.05) + t(0, 96, T["b_line"][0], 20, c["muted"], 500, tr=-.01) + t(0, 122, T["b_line"][1], 20, c["ink"], 600, tr=-.01); H = 132
        save("b", f"title{tag}-{th}", svg(W, H, b, f"{T['brand']}. {' '.join(T['b_line'])}"))
    for v in "abc":
        for k, solid in (("demo", 1), ("download", 0)):
            w = round(t.width(T[k], 17, 600, -.01) + 44)
            r = f'<rect width="{w}" height="46" rx="10" fill="{c["btn"]}"/>' if solid else f'<rect x="1" y="1" width="{w-2}" height="44" rx="9" fill="none" stroke="{c["muted"]}" stroke-width="1.5"/>'
            save(v, f"{k}-{th}", svg(w, 46, r + t(w / 2, 29, T[k], 17, c["btnt"] if solid else c["ink"], 600, "middle", -.01), T[k]))

def strip(t, th, keep=lambda n, s: save("shared", n, s), lift=0):
    """The dates one missed task really got from the scheduler (src/due.py)."""
    c = C[th]; S = T["strip"]; label = ". ".join(f"{a}: {b}" for a, b in S)
    # wide: hops that grow
    xs = [22, 118, 222, 368, 592, 902]; y = 176; b = f'<path d="M0 {y}H940" stroke="{c["line"]}" stroke-width="1.5"/>'; way = f"M{xs[0]} {y}"
    for i, (x, (d, g)) in enumerate(zip(xs, S)):
        if i:
            p = xs[i - 1]; r = (x - p) / 2; hgt = min(r * .82, 118)
            arc = f"C{p+r*.35:.1f} {y-hgt*1.33:.1f} {x-r*.35:.1f} {y-hgt*1.33:.1f} {x} {y}"; way += arc
            b += f'<path d="M{p} {y}{arc}" fill="none" stroke-width="3" stroke="{c["mint"]}"/>'
        s = '<g>'
        if i == 0: s += f'<circle cx="{x}" cy="{y}" r="12" fill="{c["bad"]}"/><path d="M{x-4} {y-4}l8 8m0-8l-8 8" stroke="{c["bg"]}" stroke-width="2.4" stroke-linecap="round"/>'
        else: s += f'<circle cx="{x}" cy="{y}" r="9" fill="{c["mint"]}"/>'
        an = "start" if i == 0 else "end" if i == len(S) - 1 else "middle"; ax = 0 if i == 0 else 940 if i == len(S) - 1 else x
        s += t(ax, y + 40, d, 19, c["ink"], 600, an, -.01) + t(ax, y + 63, g, 16, c["bad"] if i == 0 else c["muted"], 500, an) + "</g>"; b += s
    # one quiet pass of a dot along the hops; without motion the picture is complete
    css = f"@media(prefers-reduced-motion:no-preference){{.h{{offset-path:path('{way}');animation:d 5s .6s linear 1 both}}@keyframes d{{0%{{offset-distance:0%;opacity:0}}4%,94%{{opacity:1}}100%{{offset-distance:100%;opacity:0}}}}}}"
    b += f'<circle class="h" r="6" fill="{c["ink"]}" opacity="0"/>'
    keep(f"strip-{th}", svg(940, 246 - lift, b, label, css).replace(f"0 0 940 {246 - lift}", f"0 {lift} 940 {246 - lift}"))
    ys = [18, 56, 98, 148, 208, 280]; b = f'<path d="M15 {ys[0]}V{ys[-1]}" stroke="{c["mint"]}" stroke-width="3"/>'
    for i, (yy, (d, g)) in enumerate(zip(ys, S)):
        b += (f'<circle cx="15" cy="{yy}" r="12" fill="{c["bad"]}"/><path d="M11 {yy-4}l8 8m0-8l-8 8" stroke="{c["bg"]}" stroke-width="2.4" stroke-linecap="round"/>' if i == 0 else f'<circle cx="15" cy="{yy}" r="8" fill="{c["mint"]}"/>')
        b += t(44, yy + 6, d, 18, c["ink"], 600, tr=-.01) + t(130, yy + 6, g, 17, c["bad"] if i == 0 else c["muted"], 500)
    keep(f"strip-phone-{th}", svg(360, 300, f'<path fill="{PAGE[th]}" d="M0 0H360V300H0z"/>' + b, label))

# ------------------------------------------------------------------ rasters: real screens, cropped and framed
class Sheet:
    def __init__(s, page, raw=RAW): s.p = page; s.raw = raw; s.log = []
    def __call__(s, v, name, w, h, body, css="", q=88):
        face = base64.b64encode((FONTS / "geist-latin.woff2").read_bytes()).decode(); cyr = base64.b64encode((FONTS / "geist-cyrillic.woff2").read_bytes()).decode()
        f = s.raw / "_sheet.html"
        f.write_text(f"<!doctype html><meta charset=utf8><style>@font-face{{font-family:G;src:url(data:font/woff2;base64,{face});font-weight:100 900}}@font-face{{font-family:G;src:url(data:font/woff2;base64,{cyr});font-weight:100 900;unicode-range:U+0400-052F}}*{{box-sizing:border-box;margin:0}}body{{width:{w}px;height:{h}px;position:relative;font-family:G;-webkit-font-smoothing:antialiased}}.s{{position:absolute;overflow:hidden;border-radius:14px}}.s img{{position:absolute;display:block;max-width:none}}.s::after{{content:'';position:absolute;inset:0;border-radius:inherit;box-shadow:inset 0 0 0 1px var(--e)}}.a{{position:absolute}}{css}</style>{body}")
        s.p.set_viewport_size(dict(width=w, height=h)); s.p.goto(f.as_uri()); s.p.evaluate("document.fonts.ready"); s.p.wait_for_timeout(120)
        im = Image.open(io.BytesIO(s.p.screenshot(omit_background=True))); d = R / v / "assets"; (d / name).parent.mkdir(parents=True, exist_ok=True)
        im.save(d / f"{name}.webp", quality=q, method=6); s.log.append((f"{v}/{name}", im.size, (d / f"{name}.webp").stat().st_size // 1024))

def shot(raw, x, y, w, h, cx=0, cy=0, k=1.0, edge="", r=14, iw=None):
    """A crop of a raw picture: (cx, cy) of the screen in CSS px stands at the corner, k is the scale."""
    im = Image.open(SHOTS / f"{raw}.png"); W = im.width / 2 * k
    return f'<div class=s style="left:{x}px;top:{y}px;width:{w}px;height:{h}px;border-radius:{r}px;--e:{edge}"><img src="{raw}.png" style="width:{W}px;left:{-cx*k}px;top:{-cy*k}px"></div>'

def rasters(s, th):
    c = C[th]; e = c["edge"]; ed, el = "rgba(255,255,255,.17)", "rgba(0,0,0,.15)"
    lab = lambda x, y, L, sz=20, acc=c["ink"]: f'<div class=a style="left:{x}px;top:{y}px;font:600 {sz}px/1.3 G;letter-spacing:-.01em;color:{c["muted"]};white-space:nowrap"><b style="color:{acc};font-weight:600">{L[0]}</b>&ensp;{L[1]}</div>'
    # a: evening and morning
    s("a", f"night-morning-{th}", 1084, 678, lab(2, 0, T["a_left"], 23) + lab(556, 0, T["a_right"], 23, c["sun"]) + shot("miss-desk-dark", 0, 44, 530, 634, edge=ed) + shot("next-desk-light", 554, 44, 530, 634, edge=el))
    s("a", f"night-morning-phone-{th}", 390, 1078, lab(1, 0, T["a_left"], 18) + shot("miss-phone-dark", 0, 34, 390, 612, cy=52, edge=ed) + lab(1, 674, T["a_right"], 17, c["sun"]) + shot("next-phone-light", 0, 708, 390, 368, cy=172, edge=el))
    # shared crops
    s("shared", f"chat-{th}", 940, 700, shot(f"chat-{th}", 0, 0, 940, 700, cy=52, edge=e))
    s("shared", f"chat-phone-{th}", 390, 670, shot(f"chat-phone-{th}", 0, 0, 390, 670, cy=56, edge=e))
    s("shared", f"folder-{th}", 900, 354, shot(f"folder-desk-{th}", 0, 0, 900, 354, cy=100, edge=e))
    s("shared", f"folder-phone-{th}", 390, 290, shot(f"folder-phone-{th}", 0, 0, 390, 290, cy=118, edge=e))
    s("shared", f"plan-{th}", 900, 464, shot(f"plan-desk-{th}", 0, 0, 900, 464, cy=48, edge=e))
    s("shared", f"plan-phone-{th}", 390, 648, shot(f"plan-phone-{th}", 0, 0, 390, 648, cy=48, edge=e))
    s("shared", f"review-{th}", 900, 500, shot(f"review-desk-{th}", 0, 0, 900, 500, cy=80, edge=e))
    s("shared", f"next-{th}", 530, 480, shot(f"next-desk-{th}", 0, 0, 530, 480, cy=52, edge=e))
    s("shared", f"miss-{th}", 900, 276, shot(f"missed-desk-{th}", 0, 0, 900, 276, cy=366, edge=e))
    s("shared", f"miss-phone-{th}", 390, 330, shot(f"miss-phone-{th}", 0, 0, 390, 330, cy=342, edge=e))
    plate(s, th)
    # c: the question
    s("c", f"question-{th}", 1180, 548, shot(f"fog-desk-{th}", 0, 0, 1180, 548, cy=52, edge=e, r=16))
    s("c", f"question-phone-{th}", 390, 698, shot(f"fog-phone-{th}", 0, 0, 390, 698, cy=250, edge=e))
    s("c", f"reveal-{th}", 900, 262, shot(f"reveal-desk-{th}", 0, 0, 900, 262, edge=e))
    s("c", f"reveal-phone-{th}", 390, 330, shot(f"reveal-phone-{th}", 0, 0, 390, 330, edge=e))
    s("c", f"again-{th}", 900, 372, shot(f"hill-desk-{th}", 0, 0, 900, 372, cy=178, edge=e))
    s("c", f"again-phone-{th}", 390, 494, shot(f"hill-phone-{th}", 0, 0, 390, 494, cy=184, edge=e))
    s("shared", f"lesson-{th}", 1180, 588, shot(f"wide-{th}", 0, 0, 1180, 588, cy=52, edge=e))
    s("shared", f"lesson-phone-{th}", 390, 440, shot(f"lesson-phone-{th}", 0, 0, 390, 440, cy=52, edge=e))
    window(s, th)

def plate(s, th):
    """All ten models of the app, cropped from their own screens."""
    e = C[th]["edge"]; g = 12
    m = lambda n, x, y, w, h, cx, cy, k: shot(f"model-{n}-{th}", x, y, w, h, cx, cy, k, e, 12)
    w4 = 226; h4 = 168; b = m("sine", 0, 0, 618, 312, 0, 0, 1.166) + m("solids-page", 630, 0, 310, 312, 128, 286, 1.16)
    row1 = [("derivative", 212, 6, .62), ("gradient", 0, 0, .62), ("parabola", 82, 120, .62), ("slope", 160, 60, .62)]
    row2 = [("harmonic", 4, 0, .72), ("ohm", 110, 30, .62), ("binary-search", 0, 120, .62), ("powers-of-two", 160, 120, .62)]
    for j, row in enumerate((row1, row2)):
        for i, (n, cx, cy, k) in enumerate(row): b += m(n, i * (w4 + g), 324 + j * (h4 + g), w4, h4, cx, cy, k)
    s("shared", f"models-{th}", 940, 324 + 2 * h4 + g, b)
    w2 = 189; h2 = 140; b = m("sine", 0, 0, 390, 197, 0, 0, .736)
    for i, (n, cx, cy, k) in enumerate(row1 + row2): b += m(n, (i % 2) * (w2 + g), 209 + (i // 2) * (h2 + g), w2, h2, cx, cy, .56 * k / .62)
    y = 209 + 4 * (h2 + g); b += m("solids-page", 0, y, 390, 220, 85, 318, 1.0)
    s("shared", f"models-phone-{th}", 390, y + 220, b)

def window(s, th):
    c = C[th]; e = c["edge"]
    dot = lambda n, x, y: f'<div class=a style="left:{x-14}px;top:{y-14}px;width:28px;height:28px;border-radius:50%;background:{c["sun"]};color:{c["bg"]};font:700 16px/28px G;text-align:center;box-shadow:0 0 0 3px {c["bg"]}">{n}</div>'
    pts = dict(B_PTS)
    s("b", f"window-{th}", 1180, 740, shot(f"win-{th}", 0, 0, 1180, 740, edge=e, r=16) + "".join(dot(n, *p) for n, p in pts.items()))
    if (RAW / f"drawer-phone-{th}.png").exists():
        s("b", f"window-phone-{th}", 390, 892, shot(f"step-phone-{th}", 0, 0, 390, 386, edge=e) + shot(f"drawer-phone-{th}", 0, 402, 390, 490, edge=e) + "".join(dot(n, *p) for n, p in B_PHONE.items()))
B_PTS = {1: (272, 77), 2: (679, 272), 3: (985, 26), 4: (272, 159), 5: (272, 195), 6: (272, 377)}
B_PHONE = {2: (356, 352), 3: (190, 26), 1: (329, 484), 4: (329, 586), 5: (329, 631), 6: (329, 864)}

if __name__ == "__main__":
    only = sys.argv[2:] 
    with sync_playwright() as p:
        b = p.chromium.launch(); t = Type(b.new_page()); s = Sheet(b.new_context(device_scale_factor=2).new_page())
        for th in ("dark", "light"):
            titles(t, th); strip(t, th)
            if "svg" not in only: rasters(s, th)
        for l in s.log: print(*l, "KB")
        b.close()

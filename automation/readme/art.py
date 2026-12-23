"""python art.py <docs/media>: the drawn pieces of the README in five languages: title, buttons, study.
Text becomes outlines, so GitHub needs no font. CJK_FONT names a Noto Sans CJK collection."""
import os
import pathlib
import sys

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTCollection, TTFont

OUT = pathlib.Path(sys.argv[1])
INTER = pathlib.Path(__file__).resolve().parents[2] / "ui/src/assets/fonts"
cjk = next(f for f in TTCollection(os.environ["CJK_FONT"]).fonts if f["name"].getDebugName(1).startswith("Noto Sans CJK SC"))
FONTS = [TTFont(INTER / "inter-latin.woff2"), TTFont(INTER / "inter-cyrillic.woff2"), cjk]
CMAPS = [f.getBestCmap() for f in FONTS]
SETS: dict = {}


def layout(s, size, weight, track):
    """[(glyph set, glyph, scale, advance)] and the width of the line."""
    run = []
    for ch in s:
        i = next((i for i, c in enumerate(CMAPS) if ord(ch) in c), None)
        assert i is not None, f"no glyph for {ch!r}"
        if (i, weight) not in SETS:
            SETS[i, weight] = FONTS[i].getGlyphSet(location={"wght": weight})
        glyph, k = SETS[i, weight][CMAPS[i][ord(ch)]], size / FONTS[i]["head"].unitsPerEm
        run.append((SETS[i, weight], glyph, k, glyph.width * k + (0 if i == 2 else track * size)))
    return run, sum(r[3] for r in run)


def text(s, x, y, size, weight, fill, track=0.0, anchor="start", fit=None):
    run, width = layout(s, size, weight, track)
    if fit and width > fit:
        size *= fit / width
        run, width = layout(s, size, weight, track)
    x -= {"start": 0, "middle": width / 2, "end": width}[anchor]
    d = ""
    for glyphs, glyph, k, advance in run:
        pen = SVGPathPen(glyphs, lambda v: f"{v:.1f}".removesuffix(".0"))
        glyph.draw(TransformPen(pen, (k, 0, 0, -k, x, y)))
        d += pen.getCommands()
        x += advance
    return f'<path fill="{fill}" d="{d}"/>'


def save(name, w, h, body):
    (OUT / name).write_text(f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{body}</svg>\n')


LOGO = (
    "M5.900 16.000A12.5 12.5 0 0 1 27.392 7.317L23.435 11.137A7 7 0 0 0 11.400 16.000Z"
    "M24.592 24.683A12.5 12.5 0 0 1 3.100 16.000L8.600 16.000A7 7 0 0 0 20.635 20.863Z"
)
# title, demo, download, then the study: two columns, two rows, the last cell
WORDS = {
    "": ("The AI tutor that|checks you tomorrow.", "Open the web demo", "Download",
         "while they had it", "after it was gone", "Plain GPT-4", "With safeguards", "harm largely|mitigated"),
    "ru": ("ИИ-репетитор, который|проверит вас завтра.", "Открыть веб-демо", "Скачать",
           "пока был доступ", "когда его убрали", "Обычный GPT-4", "С защитными мерами", "вред во многом|смягчён"),
    "zh-CN": ("明天还会考你的|AI 导师。", "打开网页演示", "下载",
              "使用期间", "取消访问后", "普通 GPT-4", "带保护措施", "负面影响|大幅减轻"),
    "es": ("El tutor de IA que te|pone a prueba mañana.", "Abrir la demo web", "Descargar",
           "mientras lo tenían", "tras quitárselo", "GPT-4 normal", "Con protecciones", "daño mitigado|en gran parte"),
    "pt-BR": ("O tutor de IA que|testa você amanhã.", "Abrir a demo web", "Baixar",
              "com acesso", "após a retirada", "GPT-4 puro", "Com proteções", "dano reduzido|em grande parte"),
}
THEMES = {
    "dark": ("#F2F3F5", "#9AA3B5", "#3D444D", "#FF9C8F", "#66F0D0"),
    "light": ("#111318", "#59636E", "#D1D9E0", "#C2321F", "#0B7A5E"),
}
for lang, (title, demo, download, had, gone, plain, safe, last) in WORDS.items():
    for theme, (ink, mute, line, bad, good) in THEMES.items():
        end = f"{'-' if lang else ''}{lang}-{theme}.svg"
        b = f'<path transform="translate(-4 -1) scale(1.5)" fill="{ink}" d="{LOGO}"/>' + text("Crastum", 50, 35, 34, 680, ink, -0.035)
        one, two = title.split("|")
        size = min(58, *(58 * 738 / layout(t, 58, 700, -0.045)[1] for t in (one, two)))
        b += text(one, 0, 98, size, 700, ink, -0.045) + text(two, 0, 157, size, 700, ink, -0.045)
        save(f"title{end}", 740, 174, b)

        b = text(had, 430, 28, 25, 540, mute, -0.02, "end", 260) + text(gone, 738, 28, 25, 540, mute, -0.02, "end", 280)
        b += f'<path d="M0 46H740M0 132H740" stroke="{line}"/>'
        b += text(plain, 0, 98, 25, 620, ink, -0.02) + text("+48%", 430, 106, 46, 650, ink, -0.04, "end")
        b += text("−17%", 738, 106, 46, 700, bad, -0.04, "end")
        b += text(safe, 0, 184, 25, 620, ink, -0.02, fit=265) + text("+127%", 430, 192, 46, 650, ink, -0.04, "end")
        for y, part in zip((176, 205), last.split("|")):
            b += text(part, 738, y, 25, 620, good, -0.02, "end", 280)
        save(f"study{end}", 740, 218, b)

        w = round(layout(demo, 17, 640, -0.02)[1]) + 40
        save(f"demo{end}", w, 48, f'<rect width="{w}" height="48" rx="10" fill="#FFB296"/>' + text(demo, w / 2, 30, 17, 640, "#0D1626", -0.02, "middle"))
        w = max(112, round(layout(download, 17, 640, -0.02)[1]) + 52)
        save(f"download{end}", w, 48, f'<rect x="1" y="1" width="{w - 2}" height="46" rx="9" fill="none" stroke="{ink}" stroke-width="2"/>' + text(download, w / 2, 30, 17, 640, ink, -0.02, "middle"))

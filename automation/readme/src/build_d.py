"""md/d.<lang>.md and the pictures of d/assets -> d/README[.<lang>].md and its preview as GitHub shows it.
   python build_d.py en ru             into automation/readme/d (not in git)
   python build_d.py --install         the finished pages and pictures into the repository"""
import glob, json, re, shutil, subprocess, sys
from pathlib import Path
R = Path(__file__).resolve().parent.parent; REPO = R.parent.parent
CSS = (Path(__file__).resolve().parent / "preview.css").read_text()
JS = """const S=[...document.querySelectorAll('source')].map(s=>[s,s.media]);
const set=t=>{document.documentElement.className=t;S.forEach(([s,m])=>{const w=m.includes('max-width'),d=m.includes('dark');s.media=(d&&t!=='dark')?'not all':w?'(max-width: 600px)':'all'})};
set(new URLSearchParams(location.search).get('theme')||'dark');
addEventListener('message',e=>{if(e.data==='dark'||e.data==='light')set(e.data)});
document.querySelectorAll('a:not([href^="#"])').forEach(a=>{a.target='_blank';a.rel='noopener'})"""
NAMES = {"en": "English", "ru": "Русский", "de": "Deutsch", "es": "Español", "pt-BR": "Português (Brasil)", "zh-CN": "简体中文"}
file = lambda l: "README.md" if l == "en" else f"README.{l}.md"
def langs(l): return "<sub>" + " · ".join(f"<b>{n}</b>" if k == l else f'<a href="{file(k)}">{n}</a>' for k, n in NAMES.items()) + "</sub>"
def pic(l, name, alt, width=' width="100%"'):
    d = R / "d/assets" / l; ext = "svg" if (d / f"{name}-light.svg").exists() else "webp"; a = f"assets/{l}/"
    need = [f"{name}-{t}.{ext}" for t in ("light", "dark")]; phone = (d / f"{name}-phone-light.{ext}").exists()
    assert all((d / n).exists() for n in need), (l, name); s = ""
    # No space in the phone query: when the reader picks a theme on GitHub, its script finds "prefers-color-scheme: dark"
    # and replaces the whole media, max-width included, so a desktop would get the phone picture.
    if phone: s = f'<source media="(prefers-color-scheme:dark) and (max-width: 600px)" srcset="{a}{name}-phone-dark.{ext}"><source media="(max-width: 600px)" srcset="{a}{name}-phone-light.{ext}">'
    return f'<picture>{s}<source media="(prefers-color-scheme: dark)" srcset="{a}{name}-dark.{ext}"><img src="{a}{name}-light.{ext}" alt="{alt}"{width}></picture>'
def page(v, t, name):
    exe = glob.glob("/nix/store/*-cmark-gfm-0.29.0.gfm.13/bin/cmark-gfm")[0]
    h = subprocess.run([exe, "--unsafe", "-e", "table", "-e", "autolink", "-e", "strikethrough", "-e", "tagfilter"], input=t, text=True, capture_output=True, check=True).stdout
    slug = lambda s: re.sub(r"[^\w\- ]", "", re.sub("<.*?>", "", s).lower()).strip().replace(" ", "-")
    h = re.sub(r"<h([2-4])>(.*?)</h\1>", lambda m: f'<h{m[1]} id="{slug(m[2])}">{m[2]}</h{m[1]}>', h)
    (R / v / name).write_text(f"<!doctype html><html lang=en><meta charset=utf8><meta name=viewport content='width=device-width'><title>README {v}</title><style>{CSS}</style><body>{h}<script>{JS}</script>")
def build(l):
    t = (R / f"src/md/d.{l}.md").read_text(); T = json.loads((R / f"src/text/{l}.json").read_text())
    head = re.findall(r"^## (.*)$", t[:t.index("sha256sum")], re.M)[-1]     # the section with the installers
    anchor = re.sub(r"[^\w\- ]", "", head.lower()).strip().replace(" ", "-")
    b = f'<a href="https://mountain-beaver.github.io/crastum/">{pic(l, "demo", T["demo"], "")}</a>&nbsp; <a href="#{anchor}">{pic(l, "download", T["download"], "")}</a>'
    t = re.sub(r'\{\{pic (\S+) "(.*?)"\}\}', lambda m: pic(l, m[1], m[2]), t)
    t = t.replace("{{langs}}", langs(l)).replace("{{buttons}}", b)
    assert "{{" not in t, l; assert not re.search(r"<script|<style|style=", t)
    (R / "d" / file(l)).write_text(t); page("d", t, f"gh-{l}.html"); print(l, len(t.split()), "words", sum(1 for _ in re.finditer("<picture", t)), "pictures")
def install():
    media = REPO / "docs/media/readme"
    for l in NAMES:
        (media / l).mkdir(parents=True, exist_ok=True)
        for f in sorted((R / "d/assets" / l).iterdir()): shutil.copyfile(f, media / l / f.name)
        (REPO / file(l)).write_text((R / "d" / file(l)).read_text().replace(f"assets/{l}/", f"docs/media/readme/{l}/"))
if __name__ == "__main__":
    if sys.argv[1:] == ["--install"]: install()
    else:
        for l in sys.argv[1:] or ["en", "ru"]: build(l)

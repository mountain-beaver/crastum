"""The raw screens of README d in one language and both themes: the running web app, only its clock is moved.
   Run by shoot.py (README_LANG, README_DIST). Writes raw/d-<lang>/*.png and points.json (where the numbers stand)."""
import json, sys
from learner import *
from scenes import blur, center
SRC = Path(__file__).resolve().parent
T = json.loads((SRC / f"text/{LANG}.json").read_text())
SHOWN = LANG if LANG in T.get("ui", LANG) else "en"
POINTS = {}

def middle(l, sel, dx=0, right=False):
    b = l.p.locator(sel).first.bounding_box(); assert b, sel
    return [round(b["x"] + (b["width"] if right else b["width"] / 2) + dx, 1), round(b["y"] + b["height"] / 2, 1)]

def low(l, sel): b = l.p.locator(sel).first.bounding_box(); return b["y"] + b["height"]

def pair(b, o, theme):
    for tag, widths in (("desk", (530,)), ("phone", (390, 405, 420))):
        low = 636 if tag == "desk" else 664
        while (more := take_pair(b, o, theme, tag, [(w, h) for w in widths for h in range(low, 790, 6)])): low = more

def take_pair(b, o, theme, tag, sizes):
    """One learner: a miss at 19:12, the same question with other numbers at 08:05. The size grows until a long
    translation fits: the button beside the field, the whole reason of the miss, no line of the second screen
    cut by the lower edge (then the height it needs is returned and both are taken again)."""
    l = Learner(b, o, 530, 700, theme=theme); p = l.p; l.go("start"); l.speak(SHOWN)
    l.go("course/derivative"); course(l, 0, 15); task = p.locator("[data-testid=course-task]").first
    for w, h in sizes:
        p.set_viewport_size(dict(width=w, height=h)); l.tick(150); center(l, "[data-testid=course-task]", 0, "start")
        field, button = (task.locator(x).bounding_box() for x in ("[data-testid=answer-input]", "[data-testid=course-check]"))
        said = task.locator("[data-testid=course-said]").bounding_box()
        if button["y"] < field["y"] + 20 and said["y"] + said["height"] <= h - 10: break
    else: raise SystemExit(f"{LANG} {tag}: the miss does not fit")
    blur(l); l.tick(400); l.shot(f"miss-{tag}-{theme}")
    l.day(1, 8, 5); l.go("practice"); p.locator("[data-testid=review-start]").click(); l.tick(700); blur(l); l.shot(f"next-{tag}-{theme}")
    item = p.locator("[data-testid=review-item]").bounding_box(); POINTS["pair-" + tag] = dict(w=w, h=h, top=item["y"], end=low(l, "[data-testid=review-check]"))
    # Links are taller than their words: the words are the 18 px in the middle.
    cut = p.evaluate("h=>Math.max(0,...[...document.querySelectorAll('main a,main button,main p,main span')].map(e=>e.getBoundingClientRect()).filter(r=>r.height&&r.height<60).map(r=>(r.top+r.bottom)/2).filter(m=>m-9<h&&m+9>h-3))", h - 2)
    assert not l.errors, l.errors; l.ctx.close()
    return round(cut) + 25 if cut and tag == "desk" else 0

def rooms(b, o, theme):
    """The window with its sidebar, the plan and the folder of a learner with six days of work."""
    l = studied(b, o, folder_name=T["folder"], theme=theme); p = l.p; l.speak(SHOWN)
    def folder_row(): return p.locator("[data-testid=sidebar]").get_by_text(T["folder"], exact=True).first
    p.set_viewport_size(dict(width=1180, height=692)); l.go("course/gradient-descent")
    # The text from its title on; a longer translation gets a taller window, so the goal is never cut.
    top = """e=>{let s=e.parentElement;while(s.scrollHeight<=s.clientHeight+1||!/auto|scroll/.test(getComputedStyle(s).overflowY))s=s.parentElement;
        const part=e.closest('section');s.scrollBy({top:part.querySelector('h2').getBoundingClientRect().top-72,behavior:'instant'});
        return part.querySelector('[data-testid=goal]').getBoundingClientRect().bottom}"""
    text = p.locator("[data-testid=course-text]").nth(1); h = max(692, round(text.evaluate(top)) + 14)
    p.set_viewport_size(dict(width=1180, height=h)); l.tick(300); text.evaluate(top); l.tick(500); blur(l); l.shot(f"win-{theme}"); POINTS["window-h"] = h
    side = p.locator("[data-testid=sidebar]").bounding_box(); x = side["x"] + side["width"]
    y = lambda s: middle(l, s)[1]
    hb = p.locator("[data-testid=handle]").first.bounding_box(); pr = p.locator("[data-testid=course-progress]").bounding_box(); fb = folder_row().bounding_box()
    POINTS["window"] = {1: [x, y('[data-testid=sidebar] button[aria-keyshortcuts="Alt+N"]')], 2: [hb["x"] - 18, hb["y"] + 24], 3: [pr["x"] - 40, pr["y"] + pr["height"] / 2],
                        4: [x, y("[data-testid=nav-practice]")], 5: [x, y("[data-testid=nav-plan]")], 6: [x, fb["y"] + fb["height"] / 2]}
    folder_row().click(); l.tick(500); route = p.locator("[data-testid=shell]").get_attribute("data-route")
    for vw, vh, tag in ((900, 640, "desk"), (390, 760, "phone")):
        p.set_viewport_size(dict(width=vw, height=vh))
        l.go("plan/route"); blur(l); l.shot(f"plan-{tag}-{theme}"); POINTS["plan-" + tag] = low(l, "[data-testid=next-step]")
        l.go(route); blur(l); l.shot(f"folder-{tag}-{theme}")
        POINTS[f"folder-{tag}-top"] = p.locator("[data-testid=place-page] h1, [data-testid=place-page] h2").first.bounding_box()["y"]
        POINTS["folder-" + tag] = p.locator("[data-testid=place-prepare]").evaluate("e=>{let n=e;while(n.getBoundingClientRect().width<300||n.getBoundingClientRect().height<60)n=n.parentElement;return n.getBoundingClientRect().bottom}")
    l.go("course/gradient-descent"); center(l, "[data-testid=course-text]", 1, "start"); blur(l); l.shot(f"step-phone-{theme}")
    pb = p.locator("[data-testid=course-progress]").bounding_box(); POINTS["step"] = {3: [pb["x"] + pb["width"] / 2, pb["y"] + 48]}
    l.go("start"); p.locator("[data-testid=header] button").first.click(); l.tick(600); p.mouse.move(380, 740); l.tick(200); l.shot(f"drawer-phone-{theme}")
    side = p.locator("[data-testid=sidebar]").bounding_box(); x = side["x"] + side["width"]; fb = folder_row().bounding_box()
    POINTS["drawer"] = {1: [x, y('[data-testid=sidebar] button[aria-keyshortcuts="Alt+N"]')], 4: [x, y("[data-testid=nav-practice]")], 5: [x, y("[data-testid=nav-plan]")], 6: [x, fb["y"] + fb["height"] / 2]}
    assert not l.errors, l.errors; l.ctx.close()

def models(b, o, theme):
    l = Learner(b, o, 560, 900, theme=theme); l.go("start"); l.speak(SHOWN)
    for t in ("sine", "parabola", "slope", "harmonic", "ohm", "binary-search", "powers-of-two"):
        l.go(f"lab/{t}"); blur(l); l.shot(f"model-{t}-{theme}", "[data-testid=scene-canvas]")
    l.go("lab/solids"); blur(l); l.shot(f"model-solids-page-{theme}")
    for c, i, n in (("gradient-descent", 3, "gradient"), ("derivative", 1, "derivative")):
        l.go("course/" + c); center(l, "[data-testid=course-text]", i, "start"); blur(l); l.shot(f"model-{n}-{theme}", "[data-testid=stage]")
    assert not l.errors, l.errors; l.ctx.close()

if __name__ == "__main__":
    RAW.mkdir(parents=True, exist_ok=True); what = sys.argv[1:] or ["pair", "rooms", "models"]
    with app() as (b, o):
        for th in ("dark", "light"):
            for n in what: globals()[n](b, o, th); print(LANG, th, n, flush=True)
    f = RAW / "points.json"; old = json.loads(f.read_text()) if f.exists() else {}
    f.write_text(json.dumps({**old, **POINTS}, indent=1))

"""A learner with a few days of real work, made through the real controls of the web app."""
import sys
from pathlib import Path
REPO = Path(__file__).resolve().parents[3]
W = f"{REPO}/ui/tests/"
sys.path[:0] = [W + "core", W + "e2e"]
from answers import enter, pack, right_value, wrong_value
from app import *

def course(l, i, value):
    t = l.p.locator("[data-testid=course-task]").nth(i)
    t.evaluate("e=>e.scrollIntoView({block:'center'})"); l.tick(250)
    f = t.locator("[data-testid=answer-input]")
    if f.count(): f.fill(str(value))
    else: t.locator("[data-testid=choice]").nth(value).click()
    t.locator("[data-testid=course-check]").click(); l.tick(350)
    return t

def topic(l, name, plan):
    """plan: 'r' or 'w' (wrong, then right) for the first tasks of a built-in topic."""
    l.go(f"lesson&thread=t-{name}"); p = l.p
    p.wait_for_selector("[data-testid=question][data-task]")
    ts = pack(name)["tasks"]
    for i, c in enumerate(plan):
        a = ts[i]["answer"]
        if c == "w":
            enter(p, name, a, wrong_value(ts[i])[0]); p.locator("[data-testid=feedback-wrong]").wait_for(); l.tick(150)
            continue_ = i + 1 == len(plan)
            if continue_: return
        enter(p, name, a, right_value(a)); p.locator("[data-testid=feedback-correct]").wait_for(); l.tick(150)
        if i + 1 < len(plan):
            p.locator("[data-testid=next-task]").click()
            p.wait_for_function("id=>document.querySelector('[data-testid=question]')?.dataset.task===id", arg=ts[i+1]["id"])

def folder(l, name, date, move):
    p = l.p; l.go("start")
    p.get_by_role("button", name="New folder").first.click()
    p.locator("[data-testid=folder-name]").fill(name)
    p.get_by_role("radio", name="Mathematics", exact=True).check()
    p.locator("[data-testid=folder-date]").fill(date)
    p.locator("[data-testid=folder-save]").click(); l.tick(500)
    fold = p.locator("[data-testid=builtin-fold]")
    if fold.get_attribute("aria-expanded") != "true": fold.click(); l.tick(300)
    for title in move:
        row = p.locator("[data-testid=builtin-lesson], [data-testid=builtin-topic]").filter(has_text=title).first
        row.hover(); row.get_by_role("button").last.click(); l.tick(250)
        p.get_by_role("menuitem", name="Move to").click(); l.tick(250)
        p.get_by_role("menuitem", name=name).click(); l.tick(400)

def studied(b, o, folder_name="Calculus test", **k):
    """Six days of work before Wed 23 December: two topics settled, two missed, one new lesson."""
    l = Learner(b, o, w=1280, h=800, at=dt.datetime(2026, 12, 17, 18, 40), **k)
    topic(l, "slope", "rr"); topic(l, "sine", "rrr")
    l.day(1, 19, 0); review_all(l)
    l.day(2, 19, 10); review_all(l)
    l.day(2, 18, 30)
    l.go("course/derivative"); course(l, 0, 5); course(l, 1, "6+h")
    l.go("course/gradient-descent"); course(l, 0, 2.3)
    topic(l, "harmonic", "rw"); topic(l, "binary-search", "rw"); topic(l, "parabola", "w")
    folder(l, folder_name, "2027-01-02", ["Slope of a line", "The derivative as slope"])
    l.day(1, 19, 12)
    return l

import json
PACKS = REPO / "packs"
def find_task(pack_id, task_id, prompt):
    n = pack_id.split(".", 1)[1]; f = PACKS / f"{n}.json"
    if not f.exists(): f = PACKS / "lessons" / f"{n}.json"
    t = next(x for x in json.loads(f.read_text())["tasks"] if x["id"] == task_id)
    for v in [t, *(t.get("variants") or [])]:
        if " ".join(v["prompt"].split()) in " ".join(prompt.split()): return n, v
    raise KeyError(prompt)

def answer_head(l, right=True):
    p = l.p; it = p.locator("[data-testid=review-item]"); it.wait_for(timeout=15000)
    n, t = find_task(it.get_attribute("data-pack"), it.get_attribute("data-task"), it.inner_text())
    a = t["answer"]; v = right_value(a) if right else t["misconceptions"][0]["answers"][0]
    enter(p, n, a, v, check="[data-testid=review-check]")
    p.locator("[data-testid=review-verdict]").wait_for(timeout=15000); l.tick(200)
    return t

def review_all(l):
    p = l.p; l.go("practice"); s = p.locator("[data-testid=review-start]")
    if not s.count(): return 0
    s.click(); n = 0
    while True:
        answer_head(l); n += 1
        b = p.get_by_test_id("review-next"); last = b.inner_text().strip() != "Next item"; b.click(); l.tick(250)
        if last: return n

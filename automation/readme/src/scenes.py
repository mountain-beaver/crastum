"""All raw pictures of the README, both themes. Everything is the running web app; only the clock is moved."""
from learner import *
import sys
def clip(l,name,y,h,x=0,w=None):
    l.shot(name, clip=dict(x=x,y=y,width=w or l.p.viewport_size["width"],height=h))
def blur(l): l.p.evaluate("document.activeElement?.blur()"); l.p.mouse.move(2,2); l.tick(150)
def center(l,sel,i=0,block="center"):
    l.p.locator(sel).nth(i).evaluate("(e,b)=>e.scrollIntoView({block:b})",block); l.tick(500)

def pair(b,o,theme,w,tag):
    l=Learner(b,o,w,636 if w>450 else 680,theme=theme); p=l.p
    l.go("course/derivative"); t=course(l,0,15); center(l,"[data-testid=course-task]",0,"start"); blur(l); l.tick(400)
    l.shot(f"miss-{tag}-{theme}")
    print(tag,theme,"miss",t.bounding_box(), p.locator("[data-testid=stage]").bounding_box())
    l.day(1,8,5); l.go("practice"); p.locator("[data-testid=review-start]").click(); l.tick(700); blur(l)
    l.shot(f"next-{tag}-{theme}"); print(" next",p.locator("[data-testid=review-item]").bounding_box())
    answer_head(l); l.tick(500); blur(l); l.shot(f"right-{tag}-{theme}")
    assert not l.errors, l.errors; l.ctx.close()

def ask(b,o,theme):
    for w,h,tag in ((900,720,"desk"),(390,640,"phone")):
        l=Learner(b,o,w,h,theme=theme); l.go("course/derivative"); center(l,"[data-testid=course-task]",0,"start"); blur(l); l.shot(f"ask-{tag}-{theme}")
        print("ask",tag,l.p.locator("[data-testid=course-task]").first.bounding_box())
        course(l,0,15); center(l,"[data-testid=course-task]",0,"start"); blur(l); l.shot(f"missed-{tag}-{theme}"); l.ctx.close()

def extra(b,o,theme):
    l=studied(b,o,theme=theme); p=l.p
    p.set_viewport_size(dict(width=390,height=760)); l.go("start"); p.locator("[data-testid=header] button").first.click(); l.tick(600); p.mouse.move(380,740); l.tick(200); l.shot(f"drawer-phone-{theme}")
    p.set_viewport_size(dict(width=1180,height=680)); l.go("course/derivative"); p.keyboard.press("Control+b"); l.tick(600)
    center(l,"[data-testid=course-text]",1); blur(l); l.shot(f"wide-{theme}")
    assert not l.errors, l.errors; l.ctx.close()
    l=Learner(b,o,900,640,theme=theme); p=l.p; l.go("course/derivative"); course(l,0,15); l.day(1,8,5); l.go("practice"); p.locator("[data-testid=review-start]").click(); l.tick(700); blur(l); l.shot(f"again-desk-{theme}"); l.ctx.close()

def fog(b,o,theme):
    say=lambda p: p.locator("[data-testid=course] button").filter(has_text="I cannot tell").first
    for w,h,tag in ((1180,640,"desk"),(390,940,"phone")):
        l=Learner(b,o,w,h,theme=theme); p=l.p; l.go("course/gradient-descent")
        if w>959: p.keyboard.press("Control+b"); l.tick(500)
        blur(l); l.shot(f"fog-{tag}-{theme}"); print("fog",tag,say(p).bounding_box())
        if w>959: p.set_viewport_size(dict(width=900,height=700)); l.go("course/gradient-descent")
        say(p).click(); l.tick(2500); blur(l); l.shot(f"reveal-{tag}-{theme}","[data-testid=stage]")
        if w>959: p.set_viewport_size(dict(width=900,height=700))
        l.go("course/gradient-descent"); course(l,4,0)
        for d in range(1,40):
            l.day(1,20,d); l.go("practice",400); s=p.locator("[data-testid=review-start]")
            if not s.count(): continue
            s.click(); l.tick(600)
            if "hill" in p.locator("[data-testid=review-item]").inner_text(): break
            answer_head(l)
        blur(l); l.shot(f"hill-{tag}-{theme}"); print("hill",tag,d,p.locator("[data-testid=review-item]").bounding_box(),p.locator("[data-testid=review-check]").bounding_box())
        assert not l.errors, l.errors; l.ctx.close()

def window(b,o,theme):
    l=studied(b,o,theme=theme); p=l.p; w=1180
    p.set_viewport_size(dict(width=w,height=740)); l.go("course/gradient-descent"); center(l,"[data-testid=course-text]",1); blur(l); l.shot(f"win-{theme}")
    for vw,vh,tag in ((900,640,"desk"),(390,760,"phone")):
        p.set_viewport_size(dict(width=vw,height=vh))
        l.go("course/derivative"); center(l,"[data-testid=course-text]",1,"start" if vw<500 else "center"); blur(l); l.shot(f"lesson-{tag}-{theme}")
        l.go("course/gradient-descent"); center(l,"[data-testid=course-text]",1,"start"); blur(l); l.shot(f"step-{tag}-{theme}")
        l.go("practice"); blur(l); l.shot(f"review-{tag}-{theme}")
        l.go("plan/route"); blur(l); l.shot(f"plan-{tag}-{theme}")
        l.go("plan/map"); blur(l); l.shot(f"map-{tag}-{theme}")
        l.go("start"); blur(l); l.shot(f"start-{tag}-{theme}")
    route=None
    p.set_viewport_size(dict(width=1180,height=740)); l.go("start"); p.locator("[data-testid=sidebar]").get_by_text("Calculus test",exact=True).click(); l.tick(500)
    route=p.locator("[data-testid=shell]").get_attribute("data-route")
    for vw,vh,tag in ((900,640,"desk"),(390,760,"phone")):
        p.set_viewport_size(dict(width=vw,height=vh)); l.go(route); blur(l); l.shot(f"folder-{tag}-{theme}")
    assert not l.errors, l.errors; l.ctx.close()

def models(b,o,theme):
    l=Learner(b,o,560,900,theme=theme,scale=2); p=l.p
    for t in ["sine","parabola","slope","harmonic","ohm","binary-search","powers-of-two"]:
        l.go(f"lab/{t}"); s="[data-testid=scene-canvas]"
        print(theme,t,p.locator(s).first.bounding_box()); blur(l); l.shot(f"model-{t}-{theme}",s)
    l.go("lab/solids"); print(p.evaluate("[...document.querySelectorAll('main [data-testid]')].map(e=>e.dataset.testid+':'+Math.round(e.getBoundingClientRect().width)+'x'+Math.round(e.getBoundingClientRect().height)).join(' ')")); blur(l); l.shot(f"model-solids-page-{theme}")
    for c,i,n in (("gradient-descent",3,"gradient"),("gradient-descent",4,"valleys"),("derivative",1,"derivative")):
        l.go("course/"+c); center(l,"[data-testid=course-text]",i,"start"); blur(l); l.shot(f"model-{n}-{theme}","[data-testid=stage]"); print(n,p.locator("[data-testid=stage]").bounding_box())
    assert not l.errors, l.errors; l.ctx.close()

if __name__=="__main__":
    what=sys.argv[1:] or ["pair","ask","extra","fog","window","models"]
    with app() as (b,o):
        for th in ("dark","light"):
            if "pair" in what: pair(b,o,th,530,"desk"); pair(b,o,th,390,"phone")
            if "ask" in what: ask(b,o,th)
            if "fog" in what: fog(b,o,th)
            if "extra" in what: extra(b,o,th)
            if "window" in what: window(b,o,th)
            if "models" in what: models(b,o,th)

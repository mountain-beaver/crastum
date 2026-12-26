"""Audit additional states at phone dimensions and verify a placement change."""
from pathlib import Path
import os,json
from playwright.sync_api import sync_playwright
with sync_playwright() as pw:
 kw={}
 if os.getenv('CHROME'):kw['executable_path']=os.environ['CHROME']
 b=pw.chromium.launch(**kw)
 p=b.new_page(viewport={'width':360,'height':800},has_touch=True,is_mobile=True)
 p.set_default_timeout(4000)
 p.goto(Path('Atlas-Next.html').resolve().as_uri())
 p.add_script_tag(path="node_modules/axe-core/axe.min.js")
 out={}
 for name,op in zip(['plan','skill','plot','tutor','save','solid','exam'],["planner();preview()","skillInfo(10)","values()","bind(1);consent()","route('settings',2);blocked=true;save();recovery()","blocked=false;retrySave();route('lab');values(true)","quiz(2)"]):
  p.evaluate("modal.close();"+op)
  p.wait_for_timeout(120)
  out[name]=p.evaluate("""async()=> (await axe.run(document,{runOnly:{type:'tag',values:['wcag2a','wcag2aa','wcag21a','wcag21aa']},resultTypes:['violations']})).violations.map(v=>[v.id,v.nodes.map(n=>[n.target.join(' '),n.failureSummary])])""")
 p.evaluate("abortExam();quiz(1)")
 for i in [-6,-3,999,999]:
  p.fill('#num',str(i));p.click('form button')
 assert p.evaluate("diagnosis===null")
 p.get_by_text('Preview placement',exact=True).click()
 assert p.evaluate("diagnosis===null")
 p.get_by_text('Apply placement',exact=True).click()
 assert p.evaluate("pathOrder()[0]===0")
 p.reload()
 p.get_by_text('Undo last plan change',exact=True).click()
 assert p.evaluate("pathOrder()[0]===2")
 print(json.dumps(dict(engine='chromium',states=out,placement='passed')))
 assert not any(out.values())

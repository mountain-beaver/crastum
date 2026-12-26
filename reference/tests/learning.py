"""Fresh-profile checks. Clock offsets simulate elapsed review time."""
import os,sys,json
from pathlib import Path
from playwright.sync_api import sync_playwright
source=Path(sys.argv[1] if len(sys.argv)>1 else 'Atlas-Next.html')
engine=os.environ.get('ENGINE','chromium')
with sync_playwright() as pw:
 kw={}
 if engine=='chromium' and os.getenv('CHROME'):kw['executable_path']=os.environ['CHROME']
 b=getattr(pw,engine).launch(**kw)
 p=b.new_page(viewport={'width':393,'height':873},has_touch=True,is_mobile=engine!='firefox')
 p.set_default_timeout(4200)
 errors=[];requests=[]
 p.on('pageerror',lambda e: errors.append(str(e)))
 p.on('request',lambda r:requests.append(r.url) if r.url.startswith('http') else None)
 p.goto(source.resolve().as_uri())
 p.wait_for_timeout(250)
 p.tap('#choices button:nth-child(2)')
 assert p.evaluate("S().correct && !S().assisted && due(0)>Date.now()")
 p.tap('[title="Data table"]')
 assert p.locator('table').is_visible()
 assert '0.819' in p.inner_text('table')
 p.keyboard.press('Escape')
 p.tap('[title="Attach to message"]')
 p.focus('#slider');p.keyboard.press('ArrowRight')
 p.fill('#ask','Explain the saved graph');p.tap('#send')
 assert '0.819' in p.inner_text('#content')
 p.get_by_text('Allow once',exact=True).click()
 p.wait_for_function("document.querySelector('#log').innerText.includes('Attached graph')")
 assert '0.819' in p.inner_text('#log')
 assert p.evaluate("!S().assisted")
 p.evaluate("route('plan',2)")
 assert p.inner_text('.metric > div:first-child .n').strip()=='1'
 p.evaluate("route('plan')")
 p.locator('.head .outline').first.click()
 p.select_option('#goal','1')
 p.get_by_text('Preview plan',exact=True).click()
 assert p.evaluate('plan.goal')==0
 p.locator('#content .action').first.click()
 assert p.evaluate('plan.goal')==1
 p.get_by_text('Undo last plan change',exact=True).click()
 assert p.evaluate('plan.goal')==0
 p.evaluate('quiz(4,0)')
 assert not p.evaluate('running')
 p.evaluate('''()=>{const t=Date.now();Date.now=()=>t+86400010;quiz(4,0)}''')
 assert p.evaluate("running&&exam.type===4")
 assert 'wheel' in p.inner_text('.quiz')
 assert not p.locator('#hint').is_visible()
 p.fill('#num','2');p.click('form button')
 assert p.evaluate("results.at(-1).score===1")
 p.evaluate("route('lab')")
 p.click('.props .choice:last-child')
 p.get_by_text('Data table',exact=True).click()
 assert '56.549' in p.inner_text('table')
 p.keyboard.press('Escape')
 for j in range(5):
  p.evaluate('(n)=>route("skills",n)',j)
  for i in range(p.locator('.entry').count()):
   p.locator('.entry').nth(i).click()
   assert 'Sample output' in p.inner_text('#content')
   p.keyboard.press('Escape')
 assert not errors,errors
 assert not requests,requests
 print(json.dumps(dict(engine=engine,version=b.version,status='passed',details='Snapshot, score, table, plan preview and undo, 24-hour simulated transfer, cone volume, 20 sample outputs',errors=errors,network=requests)))
 b.close()

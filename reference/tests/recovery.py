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
 p.tap('[title="Notes"]')
 p.fill('#notes','A durable note')
 p.keyboard.press('Escape')
 p.fill('#ask','Saved draft')
 p.reload()
 assert p.input_value('#ask')=='Saved draft'
 assert p.evaluate("S().notes")=='A durable note'
 p.evaluate("route('settings',2)")
 backup=p.evaluate("JSON.stringify(state())")
 p.get_by_text('Simulate failed save',exact=True).click()
 assert p.locator('#storage').is_visible()
 p.get_by_text('Retry save',exact=True).last.click()
 assert p.locator('#storage').is_hidden()
 p.evaluate("go(0)");p.fill('#ask','Newer draft')
 p.evaluate("route('settings',2)")
 def upload(content):
  p.set_input_files('#backup',dict(name='backup.json',mimeType='application/json',buffer=content.encode()))
 upload(backup)
 p.get_by_text('Keep current',exact=True).click()
 assert p.evaluate('S().text')=='Newer draft'
 upload('{"v":1}')
 p.get_by_text('Invalid backup',exact=True).wait_for()
 p.keyboard.press('Escape')
 assert p.evaluate('S().text')=='Newer draft'
 upload(backup)
 p.get_by_text('Replace with backup',exact=True).click()
 assert p.evaluate('S().text')=='Saved draft'
 p.evaluate('quiz(2)')
 p.fill('#num','31')
 p.reload()
 assert p.input_value('#num')=='31'
 assert p.evaluate('running&&exam.type===2')
 p.evaluate('abortExam();go(0)')
 for option,control,expected in [(0,'Decline','Request declined'),(0,'Cancel','Request cancelled'),(2,'','Contradiction blocked'),(1,'','Simulation timed out')]:
  p.fill('#ask','Check my input')
  p.tap('#send')
  p.select_option('#scenario',str(option))
  p.get_by_text('Decline' if control=='Decline' else 'Allow once',exact=True).click()
  if control=='Cancel':p.get_by_text(control,exact=True).click()
  p.get_by_text(expected,exact=True).wait_for(timeout=6500)
  p.keyboard.press('Escape')
  assert p.input_value('#ask')=='Check my input'
 assert not requests,requests
 assert not errors,errors
 print(json.dumps(dict(engine=engine,version=b.version,status='passed',details='Notes, draft, reload, simulated save failure, backup conflict and invalid file, exam recovery, decline, cancel, contradiction, timeout',errors=errors,network=requests)))
 b.close()

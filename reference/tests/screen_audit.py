"""Run from the package root. Install Playwright and npm install --no-save axe-core."""
from pathlib import Path
import sys,os,json
from playwright.sync_api import sync_playwright
source=Path(sys.argv[1] if len(sys.argv)>1 else 'Atlas-Next.html')
engine=os.getenv('ENGINE','chromium')
report={'engine':engine,'errors':[], 'network':[], 'overflow':[], 'violations':{}, 'views':0}
views=[('lesson',0),('plan',0),('plan',1),('plan',2),('practice',0),('practice',1),('lab',0),('lab',1),('library',0),('library',1),*[('skills',n) for n in range(5)],('settings',0),('settings',1),('settings',2)]
with sync_playwright() as pw:
 kw={}
 if engine=='chromium' and os.getenv('CHROME'):kw['executable_path']=os.environ['CHROME']
 b=getattr(pw,engine).launch(**kw)
 report['version']=b.version
 for w,h in [(360,800),(1440,900),(320,640),(393,873),(768,1024),(1280,720),(640,360)]:
  c=b.new_context(viewport=dict(width=w,height=h),is_mobile=(w<800 and engine!='firefox'),has_touch=w<800,device_scale_factor=2 if w<800 else 1,reduced_motion='reduce')
  p=c.new_page()
  p.on('pageerror',lambda e:report['errors'].append([w,str(e)]))
  p.on('request',lambda r:report['network'].append(r.url) if r.url.startswith('http') else None)
  p.goto(source.resolve().as_uri())
  p.evaluate('document.fonts.ready')
  if w in (360,1440):p.add_script_tag(path='node_modules/axe-core/axe.min.js')
  for name,n in views:
   if name!='lesson':p.evaluate('([a,b])=>route(a,b)',[name,n])
   p.evaluate('()=>new Promise(requestAnimationFrame)')
   report['views']+=1
   bad=p.evaluate("""()=>[document.documentElement,...document.querySelectorAll('#viewport,#stream,#page,.composer,.hero,.work3')].filter(el=>el.clientWidth&&el.scrollWidth>el.clientWidth+2).map(el=>[el.id||el.className,el.scrollWidth,el.clientWidth])""")
   if bad:report['overflow'].append([w,name,n,bad])
   if w in (360,1440):
    issues=p.evaluate("""async()=> (await axe.run(document,{runOnly:{type:'tag',values:['wcag2a','wcag2aa','wcag21a','wcag21aa']},resultTypes:['violations']})).violations.map(v=>[v.id,v.nodes.map(n=>[n.target.join(' '),n.failureSummary])])""")
    for rule,nodes in issues:
     for node,detail in nodes:
      report['violations'].setdefault(rule,{}).setdefault(node,[w,name,n,detail])
  c.close()
 b.close()
print(json.dumps(report,indent=2))
if report['errors'] or report['network'] or report['violations'] or report['overflow']:sys.exit(1)

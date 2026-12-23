"""Check 7 topic templates across five ordinary and five transfer cycles."""
from pathlib import Path
import sys,os,json
from playwright.sync_api import sync_playwright
source=Path(sys.argv[1] if len(sys.argv)>1 else 'Atlas-Next.html')
engine=os.environ.get('ENGINE','chromium')
with sync_playwright() as pw:
 kw={}
 if engine=='chromium' and os.getenv('CHROME'):kw['executable_path']=os.environ['CHROME']
 b=getattr(pw,engine).launch(**kw)
 p=b.new_page()
 p.goto(source.resolve().as_uri())
 for k in range(7):
  p.evaluate('(k)=>{go(k);values()}',k)
  assert p.locator('tbody tr[data-now]').count()==1
  p.keyboard.press('Escape')
 for late in [False,True]:
  for k in range(7):
   seen=set()
   for repeat in range(5):
    q,v,explanation=p.evaluate('''([k,late,n])=>{results=Array.from({length:n},()=>({list:[k],type:late?4:3}));return exercise(k,late)}''',[k,late,repeat])
    assert q not in seen and explanation,(k,repeat,late,q)
    seen.add(q)
    if not late and repeat<2:expected=[[-1,0],[-3,5],[-6,-12],[90,270],[4,6],[5,7],[16,64]][k][repeat]
    else:
     n=repeat+(2 if late else 1);z=n if n%2 else -n
     m=n%9+2
     expected=([n+2+z,n,n*m,z,n*m,n,n*2**m] if late else [z,(3+n%8)**2,n,z,n,m,n*2**m])[k]
    assert v==expected,(k,q,v,expected)
 print(json.dumps(dict(engine=engine,version=b.version,status='passed',details='7 data tables, 35 standard prompts and 35 transfer prompts with expected answers and distinct prompts per topic and mode')))
 b.close()

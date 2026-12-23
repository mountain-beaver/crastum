from pathlib import Path
import json,ast
root=Path(__file__).resolve().parent
reg=json.loads((root/'registry.json').read_text())
routes=json.loads((root/'routes.json').read_text())
js=(root.parent/'prototype/atlas.js').read_text()
embedded=json.JSONDecoder().raw_decode(js.split('const skills=')[1])[0]
examples=ast.literal_eval(js.split('const samples=')[1].split('function values(')[0].strip())
assert len(reg)==len({s['id'] for s in reg})==len(examples)==len(embedded)==20
assert {s['id'] for s in reg}=={k for flow in routes['flows'].values() for k in flow}
assert not routes['flows']['solo'] and not routes['flows']['during_exam']
for skill,base,output in zip(reg,embedded,examples):
 assert skill==dict(base,sample_output=output)
 assert skill['output'] in routes['payload']
 card=(root/skill['id']/'SKILL.md').read_text()
 assert all(skill[k] in card for k in ['name','purpose','trigger','input','instruction','output','example','check','sample_output'])
print('PASS · 20 skill cards, embedded registry, routing and samples')

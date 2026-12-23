import json,sqlite3,pathlib
root=pathlib.Path(__file__).parent
p=json.loads((root/'parabola.json').read_text())
db=sqlite3.connect(':memory:')
db.executescript((root/'001.sql').read_text())
db.execute('INSERT INTO pack VALUES(?,?,?,?)',(p['id'],1,'fixture',json.dumps(p)))
seen=set()
for q in p['tasks']:
 assert q['id'] not in seen and set(q['requires'])<=seen
 seen.add(q['id'])
 a,h,k=q['goal']
 assert 0<abs(a)<=6 and max(abs(h),abs(k))<=3 and q['start']!=q['goal']
 db.execute("INSERT INTO attempt VALUES(?,?,1,?,'exam',?,1,0,1)",(q['id'],p['id'],q['id'],json.dumps(q['goal'])))
try: db.execute('UPDATE attempt SET hints=1')
except sqlite3.IntegrityError:pass
else:raise AssertionError('exam accepted hints')
assert len(seen)==4 and not db.execute('PRAGMA foreign_key_check').fetchall()
print('OK: pack, four targets, SQL, exam invariant')
db.commit()
db.executescript((root/'002.sql').read_text())
assert db.execute('pragma user_version').fetchone()==(2,)
assert db.execute('select count(*) from attempt').fetchone()==(4,)
db.executemany("insert into thread values(?,'Math','Test',1,0)",[('A',),('B',)])
db.execute("insert into session values('s','A',?,1,'shift','solo','{}',0,1,'ready')",(p['id'],))
db.execute("insert into plan values(1,null,'test',120,'active','{}')")
for statement in [
 "insert into thread_state values('B','s','','','{}','{}',1)",
 "insert into skill_preference values('audit',0)",
 "update session set hints=1 where id='s'",
 "insert into plan values(2,1,'other',120,'active','{}')"]:
 try:db.execute(statement)
 except sqlite3.IntegrityError:pass
 else:raise AssertionError(statement)
assert not db.execute('pragma foreign_key_check').fetchall()
print('PASS · migration, thread isolation, active plan and protected audit')
from math import pi,isclose
skill=json.loads((root/'skill-examples.json').read_text())
def invalid(d):
 v=d['payload']
 return [n for n,ok in [('radius_cm',1<=v['radius_cm']<=5),('height_cm',2<=v['height_cm']<=9),('slice_fraction',0<=v['slice_fraction']<=1)] if not ok]
assert not invalid(skill['accepted']) and invalid(skill['rejected'])==skill['reject_fields']
s=skill['accepted']['payload']; expected=skill['expected']
assert s['kind']=='cone'
rho=s['radius_cm']*(1-s['slice_fraction'])
assert isclose(rho,expected['slice_radius_cm']) and isclose(rho**2,expected['slice_area_in_pi_cm2'])
assert isclose(s['radius_cm']**2*s['height_cm']/3,expected['volume_in_pi_cm3'])
port=json.loads((root/'port.json').read_text())
assert all(port['request'][k]==port['receipt'][k] for k in ('session_id','request_id','client_event'))
assert port['request']['answer']['values']==p['tasks'][0]['goal']
print('PASS · geometry proposal, invalid bounds and submission examples')

import { anglesIn, normalise, num, oddAngle, reply, type Context, type Reply, type Lens, type Topic } from '../talk/tutor'

// A small local lesson. Submitted answers, hints and evidence stay in the core.
export function discuss(text: string, c: Context, finishedAngle: number | null): Reply {
  const s = normalise(text)
  const angles = anglesIn(text)
  const [a,b] = c.memory.pair
  const pt = (angle: number) => c.facts(angle)
  const height = (angle: number) => num(pt(angle).y)
  const respond = (id: string, line: string, topic: Topic, extra: Partial<Reply> = {}): Reply => ({
    intent:id, text:line, named:[], memory:{...c.memory,topic,asked:null,misses:0}, ...extra
  })
  const picture = (lens: Lens,start: number,target: number,marks: number[]=[]) =>
    ({lens,start,target,marks,pause:lens==='top'?90:null})
  const where = (at: number) => {
    const y = pt(at).y
    return Math.abs(y)<1e-8 ? 'level with the hub, so its sine is zero' :
      (y>0?'above':'below')+' the hub, so its sine is '+(y>0?'positive':'negative')
  }
  function locate(at:number, id='angle', used=false) {
    const y=pt(at).y
    const msg='At '+at+'° the cabin is '+where(at)+'.'
    const val=Math.abs(y)<1e-8?'':' Its height is '+height(at)+' in units of the wheel’s radius.'
    return respond(id,msg+val,'here',{
      model:picture('compare',at,at>180?150:210),named:[at],usedScene:used,
      memory:{...c.memory,here:at,topic:'here',asked:null,misses:0}
    })
  }
  if(/(repeat|periodic|how long is a period)/.test(s)) return respond('wave','A full turn takes the cabin back to the same position. Start a second turn and every height repeats in the same order. One cycle of sine lasts 360°.','wave',{model:picture('wave',0,360),named:[0,90,180,270,360]})
  if(/(what is an angle|how.*degrees|where.*start|counterclockwise|what.s an angle)/.test(s))return respond('start','Start at the right edge at 0°. Turn counterclockwise. A quarter turn is 90°, half a turn is 180° and a full turn is 360°. The angle tells us how far we’ve turned.','whatIs',{model:picture('compare',0,90),named:[0,90,180,360]})
  if(/(sign|negative|positive|minus|plus)/.test(s)&&/here|this point|now/.test(s)&&!angles.length&&c.angle!==null)return locate(c.angle,'here',true)
  if(oddAngle(text))return reply(text,c)
  if(/back to|go back|bring back|earlier|return to|previous/.test(s))return reply(text,c)
  if(/no more questions|stop asking|just tell|just explain|straight answer|directly|don't ask/.test(s)) {
    const at=angles[0]??finishedAngle??c.memory.here??c.angle??150
    return respond('direct','Sine is the cabin’s height relative to the hub on a wheel of radius 1. Above the hub is positive, below it is negative. At '+at+'° it’s '+height(at)+'.','direct',{named:[at],memory:{...c.memory,quiet:true,asked:null,topic:'direct',here:at}})
  }
  if(/practice|try it|try one|let me try|quiz me|test me|give me a (task|problem)|my turn|check my understanding/.test(s))
    return respond('try','Your turn. Picture the wheel before you choose a sign.','other',{action:'check'})
  if(finishedAngle!==null && !angles.length && /why|explain|negative|positive|minus|plus|right|that one|how|zero|answer/.test(s))
    return locate(finishedAngle,'review')
  if(/how far|why.*(negative|minus)|less than zero/.test(s) && !angles.length && !/left|cos|horizontal|far/.test(s)){
    return respond('sign','The hub is our zero. Going below it gives a negative reading, even though the cabin is still above the ground. Compare 150° and 210° on the same side of the wheel.','below',{model:picture('compare',150,210),named:[150,210]})
  }
  if(/speed|constant|same amount|slow|faster|equal step|same rate/.test(s)){
    return respond('speed','Watch the first 30° and the last 30° of the climb. From 0° to 30° the cabin rises by 0.5. From 60° to 90° it rises by only about 0.134. Near the top, most of the motion is sideways.','top',{model:picture('compare',0,90,[30,60]),named:[0,30,60,90]})
  }
  if(/go(es|ing)? down|drop|decreas|fall|bigger|increas|coming down|top|up first|goes up|highest|peak|getting larger/.test(s)&&!angles.length){
    return respond('climb','The angle measures how far you’ve turned. The cabin climbs until 90°, then starts descending while the angle keeps growing. Watch it pause at the top.','top',{model:picture('top',a,b,[90]),named:[a,b,90]})
  }
  if(/^(why|how come|how so|explain|why is that|i don.t get it|i don.t know|i am lost|help|i.m lost|explain it simply)$/.test(s)){
    if(c.memory.topic==='top')return respond('mirror','Imagine folding the wheel along its vertical centre line. The seats at '+a+'° and '+b+'° land on each other. Both have height '+height(a)+', even though the cabin went higher on the way.','compare',{model:picture('compare',a,b),named:[a,b]})
    if(c.memory.topic==='here'&&c.memory.here!==null)return respond('why-angle','Start on the right at 0° and turn counterclockwise. The upper half is positive. At 180° you cross through zero into the lower half. At '+c.memory.here+'° the cabin is '+where(c.memory.here)+'.','below')
    if(!c.memory.topic||c.memory.topic==='other'||c.memory.topic==='wave')return respond('basic','Imagine holding a pencil level with the cabin while someone slides a sheet of paper past it. Your pencil goes up and down. The line it leaves is the wave.','wave',{model:picture('wave',0,360),named:[0,90,180,270]})
  }
  if(/another example|start from|basics|explain sine|what is (a |the )?(unit circle|radius|sine|sin)$|what does sine|from scratch|beginner|explain simply|new to|simpler|^hi$|^hello$|what is height|what.s sine/.test(s)) {
    return respond('simple','Take the wheel’s radius as one unit. Draw a horizontal line through the hub. That line is zero. At the top the cabin is one unit above it, so sin 90° = 1. At the bottom it’s one unit below, so sin 270° = −1.','whatIs',{model:picture('compare',90,270),named:[90,270]})
  }
  if(/what about here|right here|^(and )?(here|now|this one|what about now|how about here|what about this|explain this point|what about this point)$/.test(s)&&!angles.length&&c.angle!==null) return locate(c.angle,'here',true)
  if(/cosine|\bcos\b|horizontal position|sideways|what actually turns negative/.test(s)) {
    if(angles.length||/here|now/.test(s)){
      const at=angles[0]??c.angle??30
      return respond('cosine','At '+at+'° the horizontal position is '+num(pt(at).x)+'. That’s the cosine. The sine is the height, '+height(at)+'.','projection',{model:picture('projection',at,at===30?150:30),named:[at],usedScene:!angles.length})
    }
    return respond('cosine','Cosine measures horizontal position. Compare '+a+'° and '+b+'°. The cabin moves from right to left, so its cosine changes from '+num(pt(a).x)+' to '+num(pt(b).x)+'. Its height ends where it started.','projection',{model:picture('projection',a,b),named:[a,b]})
  }
  if(/wave|graph|curve|one turn|one rotation|full turn|draw it|plot|repeat|what happens next/.test(s))return respond('wave','Follow the glowing cabin. The dot on the right stays at exactly the same height. One complete turn draws one wave.','wave',{model:picture('wave',0,360),named:[0,90,180,270,360]})
  if(/why.*(match|equal|same)|same height|same level|identical|mirror|two heights|two angles/.test(s)||angles.length>=2){
    const l=angles[0]??a,r=angles[1]??(l===b?a:b)
    const equal=Math.abs(pt(l).y-pt(r).y)<1e-8
    return respond('pair',equal?'The two heights match. Trace a horizontal line through the cabin at '+l+'°. It also passes through the point at '+r+'°. Both readings are '+height(l)+'.':'At '+l+'° the height is '+height(l)+'. At '+r+'° it’s '+height(r)+'. Compare each cabin with the line through the hub.','compare',{model:picture('compare',l,r),named:[l,r]})
  }
  if(/left/.test(s)&&!angles.length)return respond('left','Left means the horizontal position is negative. Let’s check the height separately. Compare the cabin at '+a+'° and '+b+'°. Where does it finish relative to the hub?','compare',{model:picture('compare',a,b),named:[a,b]})
  if(angles.length){
    const at=angles[0]
    if(/(thought|assume|think|guess|believe|must be)/.test(s)&&/negative|minus/.test(s)&&at>90&&at<180&&!c.memory.quiet) {
      return respond('reason','What made you pick a minus sign?','reason',{memory:{...c.memory,topic:'reason',asked:'reason',pair:[180-at,at]}})
    }
    return locate(at)
  }
  if(/below|lower half|bottom|under|negative|minus|down$/.test(s))return respond('low','The bottom half is below the hub. At 270° you’re directly under it, one whole radius down. That gives the lowest possible sine, −1.','below',{model:picture('compare',270,90),named:[90,270]})
  if(/(peak|^up$|^higher$|above|positive|^top$)/.test(s))return respond('high','Above the hub, the height is positive. The very top is at 90°, one radius above zero.','top',{model:picture('compare',90,270),named:[90,270]})
  if(/centre|center|zero|crossing|hub|ground/.test(s))return respond('origin','The hub is our zero. A cabin level with it has height 0 on either side of the wheel. That happens at 0°, 180° and again at 360°.','below',{model:picture('compare',0,180),named:[0,180,360]})
  if(/(i see|got it|makes sense|understand now|i get it)/.test(s))return respond('understood','Try a fresh angle without the wheel, or open Full workout to compare several heights.','other')
  const r=reply(text,c)
  if(r.intent==='unknown')r.text='I didn’t catch that. This offline lesson covers sine, cosine and the wave. Try an angle like “What about 210°?”'
  return r
}

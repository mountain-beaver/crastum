// The local tutor of the conversation: what it reads, what it answers, and what it never
// does (ask after "no more questions", depend on the message while a task is open).
import { describe, expect, it } from 'vitest'
import { MAX_MESSAGE, anglesIn, freshMemory, oddAngle, num, reply, sealed, type Context, type Lens, type Memory, type ModelSpec, type Reply } from './tutor'

/** Stands in for the core's board in these tests only; the page reads the core. */
const facts = (angle: number) => {
  const r = (angle * Math.PI) / 180
  const snap = (v: number) => (Math.abs(v - Math.round(v * 2) / 2) < 1e-9 ? Math.round(v * 2) / 2 : v)
  return { x: snap(Math.cos(r)), y: snap(Math.sin(r)) }
}

/** A thread: each message is answered in the context the replies before it left. */
class Thread {
  memory: Memory = freshMemory()
  model: ModelSpec | null = null
  earlier: Lens[] = []
  angle: number | null = null
  last!: Reply

  say(text: string, angle?: number): Reply {
    if (angle !== undefined) this.angle = angle
    const c: Context = { memory: this.memory, angle: this.model ? this.angle : null, model: this.model, earlier: this.earlier, facts }
    const r = reply(text, c)
    this.memory = r.memory
    const next = r.model ?? (r.restore ? { lens: r.restore, start: 30, target: 150, marks: [], pause: null } : null)
    if (next) {
      if (this.model) this.earlier.push(this.model.lens)
      this.model = next
      if (next.start !== null && next.target !== null) this.angle = next.start
      else if (this.angle === null) this.angle = next.start ?? 0
    }
    this.last = r
    return r
  }
}

describe('the conversation of the brief', () => {
  it('asks for the reason, then shows the comparison the learner can run', () => {
    const th = new Thread()
    expect(th.say('I thought sin 150° was negative.').text).toBe('What made you pick a minus sign?')
    const r = th.say('It’s on the left. Isn’t left negative?')
    expect(r.text).toBe('For the horizontal coordinate, yes. Let’s check the height. I’ll mark 30°. Move the point to 150° and compare where it starts and ends.')
    expect(r.model).toEqual({ lens: 'compare', start: 30, target: 150, marks: [], pause: null })
  })

  it('branches three ways from the same place', () => {
    const start = () => {
      const th = new Thread()
      th.say('I thought sin 150° was negative.')
      th.say('It’s on the left. Isn’t left negative?')
      return th
    }
    const up = start().say('But it goes up first.')
    expect(up.text).toBe('It does. Watch what happens around 90°.')
    expect(up.model).toMatchObject({ lens: 'top', marks: [90], pause: 90 })

    const cos = start().say('So what actually turns negative?')
    expect(cos.model?.lens).toBe('projection')
    expect(cos.text).toContain('0.87 across, to the right; at 150° it is −0.87')
    expect(cos.text).toContain('cosine')

    const wave = start().say('Why does that make a wave?')
    expect(wave.model).toMatchObject({ lens: 'wave', marks: [30, 150] })
    expect(new Set([up.text, cos.text, wave.text]).size).toBe(3)
  })

  it('answers "what about here" for the state at the time of sending', () => {
    const th = new Thread()
    th.say('I thought sin 150° was negative.')
    th.say('because it is on the left')
    const r = th.say('What about here?', 210)
    expect(r.text).toBe('At 210° the height is −0.5. Compare with 150°: both on the left, heights of opposite sign.')
    expect(r.usedScene).toBe(true)
    // The picture keeps the learner's place: it names no state to send the point to.
    expect(r.model).toMatchObject({ start: 150, target: null, marks: [210] })
    expect(r.named).toEqual([210, 150])
  })

  it('explains at once and stops asking after "no more questions"', () => {
    const th = new Thread()
    th.say('I thought sin 150° was negative.')
    const r = th.say('Just tell me. No more questions.')
    expect(r.intent).toBe('direct')
    expect(r.text).toContain('negative only while the point is below that line')
    expect(r.text).not.toMatch(/\?/)
    expect(th.memory.quiet).toBe(true)
    // Nothing the script says afterwards is a question, whatever comes.
    for (const text of ['they are the same', 'is sine negative sometimes?', 'sin 100 is negative', 'ok', 'why?', 'it is on the left', 'what about 300']) {
      expect(th.say(text, 150).text, text).not.toMatch(/\?/)
    }
    expect(th.say('you can ask me questions again').memory.quiet).toBe(false)
  })

  it('opens a task on request and brings the earlier pair back', () => {
    const th = new Thread()
    th.say('I thought sin 150° was negative.')
    th.say('left side')
    th.say('why does it make a wave')
    const back = th.say('Back to those two points')
    expect(back.restore).toBe('compare')
    expect(back.text).toBe('Here they are again: 30° and 150°, where you left them.')
    expect(th.say('I get it. Let me try.').action).toBe('check')
    expect(new Thread().say('back to the two points').intent).toBe('back-none')
  })
})

describe('other wordings', () => {
  const after = (...lines: string[]) => {
    const th = new Thread()
    for (const l of lines) th.say(l, 150)
    return th
  }
  const intent = (text: string, ...before: string[]) => after(...before).say(text, 150).intent

  it.each([
    ['it climbs before it comes down', 'up-first'],
    ['but 150 is bigger than 90', 'past-90'],
    ['which one is negative then', 'cosine'],
    ['what is the horizontal bit doing', 'cosine'],
    ['is that where the sine curve comes from', 'wave'],
    ['can we practise', 'try'],
    ['give me a problem', 'try'],
    ['quiz me', 'try'],
    ['stop asking, explain it directly', 'direct'],
    ['show that again', 'replay'],
    ['they end up level', 'same-height'],
    ['what about 240°', 'here'],
    ['and at 330?', 'here'],
    ['is sin 300 negative', 'claim-yes'],
    ['so sin 100 is negative too', 'claim-no'],
    ['what is a sine anyway', 'what-is'],
    ['how far along are we', 'plan'],
    ['thanks', 'thanks'],
    ['what about tangent', 'scope'],
    ['purple monkey dishwasher', 'unknown'],
    ['почему синус отрицательный', 'english'],
  ])('%s → %s', (text, want) => {
    expect(intent(text, 'I thought sin 150° was negative.', 'it is on the left')).toBe(want)
  })

  it('reads a first message that is a question, not a claim', () => {
    const th = new Thread()
    const r = th.say('why is sine negative sometimes')
    expect(r.intent).toBe('ask-where')
    expect(th.say('no idea').model?.lens).toBe('compare')
    expect(new Thread().say('when is a sine negative').intent).toBe('ask-where')
    const below = after('why can a sine be negative')
    expect(below.say('when the point is under the centre line').intent).toBe('below')
  })

  it('does not take "I don’t get it" for "I get it"', () => {
    expect(intent('I don’t get it', 'I thought sin 150° was negative.', 'it is on the left')).toBe('why')
    expect(intent('i get it', 'I thought sin 150° was negative.', 'it is on the left')).toBe('got-it')
  })
})

describe('short references', () => {
  it('"why?" is about the reply before it', () => {
    const texts = new Set<string>()
    for (const lead of ['it is on the left', 'but it goes up first', 'so what turns negative', 'why does that make a wave', 'just tell me', 'what is a sine']) {
      const th = new Thread()
      th.say('I thought sin 150° was negative.')
      th.say(lead)
      const r = th.say('why?')
      expect(r.intent, lead).toBe('why')
      texts.add(r.text)
    }
    expect(texts.size).toBe(6)
  })

  it('"why?" about a place explains that place', () => {
    const th = new Thread()
    th.say('I thought sin 150° was negative.')
    th.say('left')
    th.say('what about here', 210)
    expect(th.say('how come?').text).toBe('210° is past 180°, so the point is below the centre line. That alone decides the sign of the height; left or right plays no part.')
    expect(th.say('why was 100 positive').text).toContain('100° is before 180°')
  })

  it('says where the script ends instead of repeating itself', () => {
    const th = new Thread()
    th.say('I thought sin 150° was negative.')
    th.say('left')
    const first = th.say('why')
    const second = th.say('why')
    expect(second.intent).toBe('why-more')
    expect(second.text).not.toBe(first.text)
    expect(new Thread().say('why?').intent).toBe('why-what')
  })

  it('asks one clarification about "the same", never two', () => {
    const th = new Thread()
    th.say('I thought sin 150° was negative.')
    th.say('so what turns negative')
    expect(th.say('it is the same').text).toBe('The same height, or the same distance from the centre?')
    expect(th.say('hm, whichever').intent).toBe('same-both')
    expect(th.say('they are the same').text).not.toMatch(/\?$/)
    const other = new Thread()
    other.say('I thought sin 150° was negative.')
    other.say('so what turns negative')
    other.say('it is the same')
    expect(other.say('the distance').intent).toBe('same-distance')
  })
})

describe('limits said plainly', () => {
  it('admits what it cannot read, and shortens the second time', () => {
    const th = new Thread()
    const a = th.say('blorp')
    const b = th.say('blorp blorp')
    expect(a.text).toContain('not an AI model')
    expect(b.text).not.toBe(a.text)
    expect(th.memory.misses).toBe(2)
    expect(th.say('what is a sine').memory.misses).toBe(0)
  })

  it('has one reply while a task is open, whatever was written', () => {
    expect(sealed(0)).toBe(sealed(0))
    expect(sealed(1)).toBe(sealed(5))
    expect(sealed(0)).not.toMatch(/\b(positive|negative|zero|right|wrong|correct|incorrect)\b/i)
    expect(sealed(1)).not.toMatch(/\b(positive|negative|zero|right|wrong|correct|incorrect)\b/i)
  })
})

describe('reading numbers and angles', () => {
  it('finds angles and leaves counts alone', () => {
    expect(anglesIn('I thought sin 150° was negative')).toEqual([150])
    expect(anglesIn('from 30 degrees to 150')).toEqual([30, 150])
    expect(anglesIn('those 2 points')).toEqual([])
    expect(anglesIn('what about 400')).toEqual([])
  })

  it('never prints a whole number the value is not', () => {
    expect(num(0.5)).toBe('0.5')
    expect(num(-0.5)).toBe('−0.5')
    expect(num(Math.cos(Math.PI / 6))).toBe('0.87')
    expect(num(1)).toBe('1')
    expect(num(0)).toBe('0')
    expect(num(-0)).toBe('0')
    expect(num(Math.sin((89 * Math.PI) / 180))).toBe('0.9998')
    expect(num(-1e-12)).toBe('0')
    expect(num(-0.001)).toBe('−0.001')
  })
})

describe('after the review', () => {
  it('reads only whole angles of one turn', () => {
    expect(anglesIn('sin −30°')).toEqual([])
    expect(anglesIn('sin 0.5')).toEqual([])
    expect(anglesIn('sin 1000°')).toEqual([])
    expect(anglesIn('what about 400')).toEqual([])
    expect(anglesIn('sin 150° and 30 degrees')).toEqual([150, 30])
    expect(oddAngle('sin −30°')).toBe(true)
    expect(oddAngle('what about 400')).toBe(true)
    expect(oddAngle('I have 2 ideas')).toBe(false)
  })

  it('says so when a number is not an angle of the model, and leaves the point out of it', () => {
    const th = new Thread()
    th.say('I thought sin 150° was negative.')
    th.say('left')
    const r = th.say('what about 400', 210)
    expect(r.intent).toBe('range')
    expect(r.usedScene).toBeFalsy()
    expect(th.say('sin −30° is negative, right?').intent).toBe('range')
  })

  it('answers a claim about an angle on the right at that angle', () => {
    const th = new Thread()
    const r = th.say('sin 60° is negative')
    expect(r.text).toContain('60°')
    expect(r.text).not.toContain('150°')
  })

  it('takes "I don’t understand why sin 150° is negative" as a claim, not as a short reference', () => {
    expect(new Thread().say('I don’t understand why sin 150° is negative').intent).toBe('ask-reason')
  })

  it('answers "is it negative here?" at the point', () => {
    const th = new Thread()
    th.say('I thought sin 150° was negative.')
    th.say('left')
    const r = th.say('Is sine negative here?', 210)
    expect(r.usedScene).toBe(true)
    expect(r.text).toContain('210°')
  })

  it('gives a task to "just give me a task"', () => {
    expect(new Thread().say('just give me a task').action).toBe('check')
  })

  it('reads a very long message in bounded time', () => {
    const long = 'what is '.repeat(4000)
    const t0 = performance.now()
    new Thread().say(long)
    expect(performance.now() - t0).toBeLessThan(500)
    expect(MAX_MESSAGE).toBe(600)
  })
})

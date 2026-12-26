// The local tutor of the conversation (development build): a script for one topic, why a
// sine can be negative. It reads what the learner typed, the thread so far and the state
// of the model when the message was sent, and returns one reply. It is not a model and
// does not pretend to be one: what it cannot read it says so.
//
// It computes no mathematics. Every number in a reply comes from `facts`, which the
// caller fills from atlas-core (the board at that angle). It grades nothing: a message is
// never an attempt, and while a task is open the caller does not come here at all.
import { decimalMark } from '../format'
import { t } from '../../../lib/i18n'

/** What a picture in a reply is for. */
export type Lens = 'compare' | 'top' | 'projection' | 'wave'

/** The picture a reply brings: which states are marked and what the learner may run. */
export interface ModelSpec {
  lens: Lens
  /** The state the comparison starts from (drawn as an empty marker). */
  start: number | null
  /** The state the reply sends the point to ("Move to …"). */
  target: number | null
  /** Other states named by the reply. */
  marks: number[]
  /** A state the replay stops at for a moment. */
  pause: number | null
}

/** The point at an angle as the core computed it: horizontal position and height. */
export interface Fact {
  x: number
  y: number
}

export type Topic = 'reason' | 'where' | 'compare' | 'top' | 'projection' | 'wave' | 'here' | 'direct' | 'below' | 'whatIs' | 'clarify' | 'other'

/** What the script remembers between messages. Plain data: it is stored with the thread. */
export interface Memory {
  /** What the last reply was about (a short "why?" refers to it). */
  topic: Topic | null
  /** A question the tutor asked and has no answer to yet. */
  asked: 'reason' | 'where' | 'same' | null
  /** Elaborations already given, by topic. */
  whys: Partial<Record<Topic, number>>
  /** The learner asked for no more questions. */
  quiet: boolean
  /** Messages in a row the script could not read. */
  misses: number
  /** The angle the last "what about here" was about. */
  here: number | null
  /** The pair of the comparison: where it starts and where it ends. */
  pair: [number, number]
  /** Whether the one clarification about "the same" was already asked. */
  clarified: boolean
}

export const freshMemory = (): Memory => ({ topic: null, asked: null, whys: {}, quiet: false, misses: 0, here: null, pair: [30, 150], clarified: false })

export interface Context {
  memory: Memory
  /** Where the point was when the message was sent; null when no picture is open. */
  angle: number | null
  /** The picture that is open now. */
  model: ModelSpec | null
  /** Lenses of the pictures shown before the open one, oldest first. */
  earlier: Lens[]
  facts: (angle: number) => Fact
}

export type Action = 'check' | 'plan' | 'replay'

export interface Reply {
  /** Which reading of the message produced the reply (for tests and the log of the demo). */
  intent: string
  text: string
  /** A picture to open with the reply. */
  model?: ModelSpec
  /** An earlier picture to bring back: the newest one with this lens. */
  restore?: Lens
  action?: Action
  memory: Memory
  /** The reply used the state of the model at the time of sending. */
  usedScene?: boolean
  /** Angles whose height the reply disclosed: a later task is not built on them. */
  named: number[]
}

/**
 * A reading for a sentence and for the model alike: two decimals without trailing zeros,
 * the minus sign, and never a whole number the value is not (0.9998 is not printed as 1),
 * so a reading and a statement about it cannot disagree.
 */
export function num(v: number): string {
  let s = ''
  for (let d = 2; d <= 4; d++) {
    s = v.toFixed(d)
    const shown = Number(s)
    if (!Number.isInteger(shown) || Math.abs(shown - v) < 1e-9) break
  }
  if (s.includes('.')) s = s.replace(/0+$/, '').replace(/\.$/, '')
  if (Number(s) === 0) s = '0'
  return s.replace('-', '−').replace('.', decimalMark())
}

/** Lower case, plain apostrophes, no punctuation but the degree sign and the minus. */
export function normalise(text: string): string {
  return text
    .toLowerCase()
    .replace(/[’‘`]/g, "'")
    .replace(/[“”]/g, '"')
    .replace(/−/g, '-')
    .replace(/[^\p{L}\p{N}°'\-.\s]/gu, ' ')
    .replace(/\.(?!\d)/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
}

/** The longest message the script reads; the rest of a longer one is left out. */
export const MAX_MESSAGE = 600

const NUMBER = /(?:(sin|sine|at|to|about|of|angle)\s+)?(-)?(\d+(?:\.\d+)?)\s*(°|deg(?:ree)?s?\b)?/g

/** A whole angle of one turn; a signed, fractional or larger number is not one. */
const isAngle = (m: RegExpMatchArray) => m[2] === undefined && /^\d{1,3}$/.test(m[3]) && Number(m[3]) <= 360

/** Angles named in a message: "150°", "150 degrees", "sin 150", "at 150". */
export function anglesIn(text: string): number[] {
  const out: number[] = []
  for (const m of normalise(text).matchAll(NUMBER)) {
    if (!isAngle(m)) continue
    const v = Number(m[3])
    // A bare number counts when it is large enough to be an angle and not a count.
    const cued = m[1] !== undefined || m[4] !== undefined || v >= 10
    if (cued && !out.includes(v)) out.push(v)
  }
  return out
}

/** A number meant as an angle that the model cannot be set to: "−30°", "sin 400", "0.5°". */
export function oddAngle(text: string): boolean {
  for (const m of normalise(text).matchAll(NUMBER)) if (!isAngle(m) && (m[1] !== undefined || m[4] !== undefined || Number(m[3]) > 360)) return true
  return false
}

const has = (s: string, re: RegExp) => re.test(s)

const RE = {
  cyrillic: /\p{Script=Cyrillic}/u,
  askAgain: /\b(you can|feel free to|please|go ahead and) ask\b|\bask (me )?(questions|again|away)\b|questions are (fine|ok|okay)/,
  direct:
    /\b(just|simply|please just) (tell|give|explain|say)\b|no more questions|stop (asking|the questions|with the questions|questioning)|quit asking|enough questions|(give|tell) me the answer|explain (it )?(directly|plainly)|straight answer|don't ask|without (the |any )?questions|tell me (directly|straight)/,
  notGot: /\b(don't|do not|dont|didn't|still don't|not sure i) (get|understand|follow|see)\b|\b(not|isn't|unclear) clear\b|\bunclear\b|\bconfus/,
  tryIt:
    /\blet me (try|have a go|do (one|it))\b|\bi('ll| will| want to| wanna|'d like to) try\b|\bmy turn\b|\b(give|show|get) me (a|one|another|some) (problem|task|question|exercise|quiz)|\bquiz me\b|\btest me\b|\bpracti[cs]e\b|\b(another|one more|next) (one|task|problem|question|exercise)\b|\btry (one|it) (myself|on my own|alone)\b|\bon my own\b|\bcan i try\b/,
  gotIt: /\bi (get|got|see|understand) (it|that|this)\b|\bgot it\b|\bmakes sense\b|\bi see\b|\bunderstood\b|\bclear now\b/,
  replay: /\b(show|play|run|do) (that|it|this|me)?\s?(again|once more)\b|\breplay\b|\bonce more\b|^again$/,
  back: /\b(back to|go back|going back|return to|bring back|can we go back)\b|\bthose (two )?points\b|\bthe two points\b|\b(earlier|previous|before) (picture|comparison|one)\b/,
  wave: /\bwave|\bgraph\b|\bcurve\b|\bsinusoid|\bplot\b/,
  cosine:
    /\bcosine\b|\bcos\b|\bhorizontal\b|\bsideways\b|\bx[- ]?(coordinate|value|axis|position)\b|\bwhat\b.{0,40}\b(turns?|is|goes|becomes?|gets?|got|changes?|went|flips?)\b.{0,40}\b(negative|minus|sign)\b|\bwhat's negative\b|\bwhich (one|part|thing|bit|number)\b.*\b(negative|minus)\b|\bsomething (is|must be|has to be) negative\b/,
  upFirst: /\b(goes|go|going|moves?|went|climbs?|rises?|rose|gets?|heads?) (up|higher|upward|upwards)\b|\bup first\b|\bhigher first\b|\brises\b|\bclimb|\bup (and )?then (back )?down\b|\bover the top\b|\bpeak/,
  past90: /\b(bigger|more|greater|larger|past|over|above|beyond|after) (than )?90\b|\bobtuse\b/,
  here: /\bwhat about\b|\bhow about\b|\band (here|this one|now|there)\b|\bhere\b|\bthis (one|angle|spot|point|place)\b|\bwhat('s| is) (it|the (height|sine|value)|sin|sine)\b|\b(sin|sine)( of)? \d|\bat \d/,
  negative: /\bnegative\b|\bminus\b|\bbelow zero\b|\bless than zero\b|\bunder zero\b|\b< ?0\b/,
  sine: /\bsin\b|\bsine\b/,
  left: /\bleft\b|\bsecond quadrant\b|\bquadrant (2|ii|two)\b|\bother side\b|\bx is negative\b|\bwest\b/,
  below: /\bbelow\b|\bunder(neath)?\b|\bbottom\b|\blower half\b|\b(past|after|beyond|over|more than) 180\b|\bcross(es|ing)? the (centre|center|middle) ?line\b|\b(third|fourth) quadrant\b|\bdown(wards)? (side|half|part)\b/,
  same: /\bsame\b|\bequal\b|\bidentical\b|\bno (difference|change)\b|\b(didn't|did not|doesn't|does not) change\b|\bboth\b.{0,40}\b(0?\.5|half|positive)\b|\blevel\b|\bmatch(es)?\b/,
  height: /\bheight|\bhigh\b|\bup\b|\bvertical/,
  distance: /\bdistance\b|\bacross\b|\bhorizontal|\bfar\b|\bfrom the centre\b|\bfrom the center\b|\bsideways\b/,
  dontKnow: /\b(don't|do not|dont) know\b|\bno idea\b|\bnot sure\b|\bidk\b|\bdunno\b|\bno clue\b|\bjust (a )?guess|\bguess(ed|ing)?\b|\bi'm lost\b|\bim lost\b/,
  whatIs: /\bwhat('s| is| does| are) (a |the |an )?(sine|sin)\b(?! \d)|\bdefine (a |the )?sine\b|\bsine (even )?mean/,
  plan: /\bplan\b|\bprogress\b|\bwhere am i\b|\bhow far\b|\bwhat's left\b|\bwhat is left\b|\boutline\b|\bwhat (else )?(is there|can (we|you|i))\b/,
  thanks: /\bthanks?\b|\bthank you\b|\bcheers\b/,
  ok: /^(ok|okay|k|yes|yeah|yep|yup|no|nope|sure|cool|right|fine|alright|all right|hm+|oh)$/,
  scope: /\bradian|\btangent\b|\btan\b|\bderivative|\bintegral|\btriangle|\bhypotenuse|\bsohcahtoa|\bcomplex\b|\beuler|\bidentity|\bperiod\b|\bfrequency|\bamplitude/,
  why: /\bwhy\b|\bhow come\b|\bhow so\b|\bwhat do you mean\b|\bmeaning\b|\bexplain\b|\btell me more\b|\bgo on\b|\bhuh\b|\belaborate\b|\bin what way\b|^(how|more|and|so|because|what)$/,
  hello: /^(hi|hello|hey|good (morning|evening|afternoon))\b/,
}

const words = (s: string) => (s ? s.split(' ').length : 0)

/** What an elaboration of a topic says; null when the script has none. */
function elaborate(topic: Topic, c: Context): string | null {
  const [a, b] = c.memory.pair
  const fa = c.facts(a)
  switch (topic) {
    case 'reason':
      return t('lesson.talk.say.why.reason')
    case 'where':
      return t('lesson.talk.say.why.where')
    case 'compare':
      return t('lesson.talk.say.why.compare', { a, b, y: num(fa.y) })
    case 'top':
      return t('lesson.talk.say.why.top', { a, b, y: num(fa.y), top: num(c.facts(90).y) })
    case 'projection':
    case 'clarify':
      return t('lesson.talk.say.why.projection')
    case 'wave':
      return t('lesson.talk.say.why.wave')
    case 'here': {
      const h = c.memory.here
      if (h === null) return null
      const y = c.facts(h).y
      if (y === 0) return t('lesson.talk.say.hereZero', { a: h })
      return y < 0 ? t('lesson.talk.say.why.hereBelow', { a: h }) : t('lesson.talk.say.why.hereAbove', { a: h })
    }
    case 'direct':
      return t('lesson.talk.say.why.direct')
    case 'below':
      return t('lesson.talk.say.why.below')
    case 'whatIs':
      return t('lesson.talk.say.why.whatIs')
    default:
      return null
  }
}

function sides(c: Context, a: number, b: number): string {
  const xa = c.facts(a).x
  const xb = c.facts(b).x
  if (xa < 0 && xb < 0) return t('lesson.talk.say.sides.left')
  if (xa > 0 && xb > 0) return t('lesson.talk.say.sides.right')
  if (xa * xb < 0) return t('lesson.talk.say.sides.mixed')
  return t('lesson.talk.say.sides.middle')
}

/** One reply to one message. Pure: the same message in the same context gives the same reply. */
export function reply(full: string, c: Context): Reply {
  const message = full.slice(0, MAX_MESSAGE)
  const s = normalise(message)
  const m = c.memory
  const [a, b] = m.pair
  const pairSpec = (lens: Lens): ModelSpec => ({ lens, start: a, target: b, marks: lens === 'top' ? [90] : [], pause: lens === 'top' ? 90 : null })
  /** A reply that the script could read: the count of misses starts again. */
  const out = (intent: string, text: string, topic: Topic, extra: Partial<Reply> = {}, patch: Partial<Memory> = {}): Reply => ({
    intent,
    text,
    named: [],
    ...extra,
    memory: { ...m, misses: 0, asked: null, topic, ...patch },
  })
  const angles = anglesIn(message)
  const hasModel = c.model !== null

  if (has(message, RE.cyrillic)) return out('english', t('lesson.talk.say.english'), m.topic ?? 'other', {}, { asked: m.asked })

  // ---- how the learner wants to be taught
  if (has(s, RE.direct) && !has(s, RE.wave) && !has(s, RE.cosine) && !has(s, RE.tryIt)) {
    const fb = c.facts(b)
    return out('direct', t('lesson.talk.say.direct', { b, y: num(fb.y) }), 'direct', { named: [b] }, { quiet: true })
  }
  if (has(s, RE.askAgain)) return out('ask-again', t('lesson.talk.say.askAgain'), m.topic ?? 'other', {}, { quiet: false })

  if (has(s, RE.scope)) return out('scope', t('lesson.talk.say.scope'), m.topic ?? 'other', {}, { asked: m.asked })

  // ---- a short reference to the last reply ("why?", "I don't get it")
  const short = words(s) <= 6
  const claim = has(s, RE.negative) && (angles.length > 0 || has(s, RE.sine))
  const refers = short && has(s, RE.why) && !has(s, RE.wave) && !has(s, RE.cosine) && !claim && angles.length === 0 && !has(s, RE.tryIt) && !has(s, /\b(what|how) about\b/)
  // A number that is not an angle of the model is said to be one, not answered with the point's place.
  if (angles.length === 0 && oddAngle(message)) return out('range', t('lesson.talk.say.range'), m.topic ?? 'other', {}, { asked: m.asked })
  // "Is it negative here?" points at the model; it is answered there, not as a claim without a place.
  const pointing = angles.length === 0 && c.angle !== null && has(s, /\b(here|now|there)\b|\bthis (one|angle|spot|point|place)\b/)
  if (refers || (has(s, RE.notGot) && !has(s, RE.tryIt) && words(s) <= 8 && !claim && angles.length === 0)) {
    if (m.topic === null || m.topic === 'other') return out('why-what', t('lesson.talk.say.whyWhat'), 'other')
    const used = m.whys[m.topic] ?? 0
    const text = used === 0 ? elaborate(m.topic, c) : null
    return out(used === 0 && text ? 'why' : 'why-more', text ?? t('lesson.talk.say.why.more'), m.topic, { named: m.topic === 'compare' || m.topic === 'top' ? [a, b] : [] }, { whys: { ...m.whys, [m.topic]: used + 1 }, asked: m.asked })
  }

  // ---- why at a named angle
  if (has(s, RE.why) && angles.length > 0 && !claim && !has(s, RE.wave) && !has(s, RE.cosine) && !has(s, RE.tryIt)) {
    const at = angles[0]
    const y = c.facts(at).y
    const text = y === 0 ? t('lesson.talk.say.hereZero', { a: at }) : y < 0 ? t('lesson.talk.say.why.hereBelow', { a: at }) : t('lesson.talk.say.why.hereAbove', { a: at })
    return out('why-here', text, 'here', { named: [at] }, { here: at, whys: { ...m.whys, here: 1 } })
  }

  // ---- moving on to a task
  if (has(s, RE.tryIt) && angles.length === 0) return out('try', t('lesson.talk.say.try'), 'other', { action: 'check' })

  // ---- pictures: again, back
  if (has(s, RE.replay)) {
    if (!hasModel) return out('replay-none', t('lesson.talk.say.againNothing'), m.topic ?? 'other')
    return out('replay', t('lesson.talk.say.again'), m.topic ?? 'other', { action: 'replay' })
  }
  if (has(s, RE.back)) {
    const pairAsked = has(s, /\b(two|those|both) points\b|\bpair\b|\bcomparison\b/) && c.earlier.includes('compare')
    const want: Lens | null = has(s, RE.wave) ? 'wave' : has(s, RE.cosine) ? 'projection' : has(s, /\btop\b|\b90\b/) ? 'top' : pairAsked ? 'compare' : null
    const found = want ? c.earlier.includes(want) : c.earlier.length > 0
    if (!found) return out('back-none', t('lesson.talk.say.backNothing'), m.topic ?? 'other')
    const lens = want ?? c.earlier.filter((l) => l !== c.model?.lens).at(-1) ?? c.earlier.at(-1)!
    const text = lens === 'wave' ? t('lesson.talk.say.backWave') : lens === 'compare' || lens === 'top' ? t('lesson.talk.say.back', { a, b }) : t('lesson.talk.say.backOne')
    return out('back', text, lens, { restore: lens })
  }

  // ---- the threads of the topic
  if (has(s, RE.wave)) return out('wave', t('lesson.talk.say.wave'), 'wave', { model: { lens: 'wave', start: null, target: null, marks: [a, b], pause: null } })

  if (has(s, RE.cosine)) {
    const fa = c.facts(a)
    const fb = c.facts(b)
    return out('cosine', t('lesson.talk.say.cosine', { a, b, xa: num(fa.x), xb: num(fb.x), y: num(fa.y) }), 'projection', { model: pairSpec('projection'), named: [a, b] })
  }

  if (has(s, RE.upFirst)) return out('up-first', t('lesson.talk.say.upFirst'), 'top', { model: pairSpec('top') })
  if (has(s, RE.past90)) return out('past-90', t('lesson.talk.say.past90'), 'top', { model: pairSpec('top') })

  // ---- a claim about a sign
  if (claim && !has(s, RE.left) && !pointing) {
    if (angles.length === 0) {
      if (m.quiet) return out('direct', t('lesson.talk.say.direct', { b, y: num(c.facts(b).y) }), 'direct', { named: [b] })
      return out('ask-where', t('lesson.talk.say.askWhere'), 'where', {}, { asked: 'where' })
    }
    const at = angles[0]
    const y = c.facts(at).y
    if (y === 0) return out('claim-zero', t('lesson.talk.say.claimZero', { a: at }), 'here', { named: [at] }, { here: at })
    if (y < 0) return out('claim-yes', t('lesson.talk.say.claimYes', { a: at, y: num(y) }), 'here', { named: [at], model: hasModel ? { lens: 'compare', start: b, target: null, marks: [at], pause: null } : undefined }, { here: at })
    // A positive sine called negative. The first time, the reason is asked for before anything is shown.
    // The comparison with the mirror angle is for an angle on the left; elsewhere the height is simply read.
    const mirrored = at > 90 && at < 180
    if (mirrored && !hasModel && !m.quiet && m.topic === null) return out('ask-reason', t('lesson.talk.say.askReason'), 'reason', {}, { asked: 'reason', pair: [180 - at, at] })
    if (mirrored && !hasModel) {
      const pair: [number, number] = [180 - at, at]
      return out('claim-positive', t('lesson.talk.say.claimPositive', { a: pair[1], b: pair[0], y: num(c.facts(pair[1]).y) }), 'compare', { model: { lens: 'compare', start: pair[0], target: pair[1], marks: [], pause: null }, named: [...pair] }, { pair })
    }
    return out('claim-no', t('lesson.talk.say.claimNo', { a: at, y: num(y) }), 'here', { named: [at] }, { here: at })
  }

  // ---- what about this place
  if (has(s, RE.here) && (angles.length > 0 || c.angle !== null) && !has(s, RE.whatIs)) {
    const at = angles[0] ?? (c.angle as number)
    const used = angles.length === 0
    const y = c.facts(at).y
    const ref = at === b ? a : b
    const model: ModelSpec = { lens: c.model?.lens === 'projection' ? 'projection' : 'compare', start: ref, target: null, marks: [at], pause: null }
    if (y === 0) return out('here', t('lesson.talk.say.hereZero', { a: at }), 'here', { model, usedScene: used, named: [at] }, { here: at })
    const yr = c.facts(ref).y
    const text =
      yr === 0
        ? t('lesson.talk.say.hereAlone', { a: at, y: num(y) })
        : y * yr < 0
          ? t('lesson.talk.say.hereOpposite', { a: at, y: num(y), b: ref, sides: sides(c, at, ref) })
          : t('lesson.talk.say.hereSame', { a: at, y: num(y), b: ref, sides: sides(c, at, ref) })
    return out('here', text, 'here', { model, usedScene: used, named: [at, ref] }, { here: at })
  }

  // ---- an answer to the one clarification
  if (m.asked === 'same') {
    const fa = c.facts(a)
    if (has(s, RE.height) && !has(s, RE.distance)) return out('same-height', t('lesson.talk.say.same', { y: num(fa.y) }), 'compare', { named: [a, b] })
    if (has(s, RE.distance) && !has(s, RE.height)) return out('same-distance', t('lesson.talk.say.sameDistance', { x: num(Math.abs(fa.x)) }), 'projection', { named: [a, b] })
    // Still open after one clarification: both readings are answered, nothing more is asked.
    return out('same-both', t('lesson.talk.say.sameBoth', { a, b, y: num(fa.y), x: num(Math.abs(fa.x)) }), 'projection', { named: [a, b] })
  }

  // ---- the learner's reason, or what they saw
  if (has(s, RE.left)) {
    if (hasModel && (c.model?.lens === 'compare' || c.model?.lens === 'top')) return out('left-again', t('lesson.talk.say.leftAgain', { a, b }), 'compare')
    return out('left', t('lesson.talk.say.left', { a, b }), 'compare', { model: pairSpec('compare') })
  }
  if (has(s, RE.below)) return out('below', t('lesson.talk.say.below'), 'below', { model: hasModel ? undefined : { lens: 'compare', start: b, target: 210, marks: [], pause: null } })
  if (has(s, RE.same)) {
    const fa = c.facts(a)
    const plain = has(s, RE.height) || has(s, RE.distance)
    if (c.model?.lens === 'projection' && !plain && !m.clarified && !m.quiet) return out('clarify-same', t('lesson.talk.say.clarifySame'), 'clarify', {}, { asked: 'same', clarified: true })
    if (has(s, RE.distance) && !has(s, RE.height)) return out('same-distance', t('lesson.talk.say.sameDistance', { x: num(Math.abs(fa.x)) }), 'projection', { named: [a, b] })
    if (c.model?.lens === 'projection' && !plain) return out('same-both', t('lesson.talk.say.sameBoth', { a, b, y: num(fa.y), x: num(Math.abs(fa.x)) }), 'projection', { named: [a, b] })
    if (m.quiet) return out('same-height', t('lesson.talk.say.same', { y: num(fa.y) }), 'compare', { named: [a, b] })
    return out('same-height', t('lesson.talk.say.sameAsk', { y: num(fa.y) }), 'compare', { named: [a, b] }, { asked: 'where' })
  }
  if (has(s, RE.dontKnow)) {
    if (!hasModel) return out('look', t('lesson.talk.say.look', { a, b }), 'compare', { model: pairSpec('compare') })
    const text = m.topic ? elaborate(m.topic, c) : null
    if (text && (m.whys[m.topic as Topic] ?? 0) === 0) return out('why', text, m.topic as Topic, {}, { whys: { ...m.whys, [m.topic as Topic]: 1 } })
    return out('why-more', t('lesson.talk.say.why.more'), m.topic ?? 'other')
  }

  // ---- around the topic
  if (has(s, RE.hello) && words(s) <= 4) return out('hello', t('lesson.talk.say.hello'), m.topic ?? 'other', {}, { asked: m.asked })
  if (has(s, RE.whatIs)) return out('what-is', t('lesson.talk.say.whatIs'), 'whatIs')
  if (has(s, RE.plan)) return out('plan', t('lesson.talk.say.plan'), m.topic ?? 'other', { action: 'plan' })
  if (has(s, RE.gotIt)) return out('got-it', t('lesson.talk.say.gotIt'), m.topic ?? 'other')
  if (has(s, RE.thanks)) return out('thanks', t('lesson.talk.say.thanks'), m.topic ?? 'other')
  if (has(s, RE.ok)) return out('ok', t('lesson.talk.say.ok'), m.topic ?? 'other', {}, { asked: m.asked })

  // ---- not read: said plainly, and never routed to a "next" screen
  return {
    intent: 'unknown',
    text: m.misses > 0 ? t('lesson.talk.say.unknownAgain') : m.quiet ? t('lesson.talk.say.unknownQuiet') : t('lesson.talk.say.unknown'),
    named: [],
    memory: { ...m, misses: m.misses + 1 },
  }
}

/** The one reply while a task is open. It depends on nothing the learner wrote. */
export function sealed(count: number): string {
  return count === 0 ? t('lesson.talk.say.sealed') : t('lesson.talk.say.sealedAgain')
}

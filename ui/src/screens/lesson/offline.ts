// The offline tutor of the built-in topics: sine runs the Studio's local dialogue on the
// context of the model on screen, the other six answer a few plain intents from their topic
// and the readout. No model, no invented numbers: every number comes from the context.
import type { Topic } from '../../lib/demo'
import type { SceneLens } from '../../lib/bridge/chat'
import { t } from '../../lib/i18n'
import { en } from '../../lib/i18n/en'
import type { SceneBlock } from './visuals/scene'
import { discuss } from './studio/dialogue'
import { MAX_MESSAGE, type Context, type Fact, type Memory, type ModelSpec } from './talk/tutor'

export interface OfflineContext {
  topic: Topic
  /** Slider value of the model on the screen, on its step. */
  value: number
  /** Its readout in one line. */
  readout: string
  memory: Memory
  /** What the wheel shows now, and before (sine only). */
  lens: SceneLens | null
  earlier: SceneLens[]
  /** Horizontal position and height at an angle, from the topic's model. */
  facts: (angle: number) => Fact
}

export interface OfflineReply {
  intent: string
  /** Markdown. */
  text: string
  memory: Memory
  /** Moves the model, as a `scene_update` of a reply does. */
  scene: SceneBlock | null
  /** Move focus to the open task of the core. */
  task: boolean
}

export interface OfflineChip {
  id: string
  /** Shown on the chip and sent as the learner's words. */
  label: string
}

function copyMemory(m: Memory): Memory {
  return { ...m, pair: [m.pair[0], m.pair[1]], whys: { ...m.whys } }
}

/** More letters of a non-Latin script than Latin ones: the script cannot read either. */
function nonLatinScript(text: string): boolean {
  let latin = 0
  let other = 0
  for (const ch of text) {
    if (!/\p{L}/u.test(ch)) continue
    if (/\p{Script=Latin}/u.test(ch)) latin += 1
    else other += 1
  }
  return other > latin
}

/** Nothing to read, or only a greeting: the script never pretends to hold a conversation. */
function emptyOrGreeting(text: string): boolean {
  const words = text
    .toLowerCase()
    .replace(/[’‘`]/g, "'")
    .replace(/[^\p{L}\s]/gu, ' ')
    .trim()
    .split(/\s+/)
    .filter(Boolean)
  if (!words.length) return true
  const joined = words.join(' ')
  if (/^(?:hi|hello|hey|yo|greetings|hi there|hello there|hey there|good morning|good afternoon|good evening)$/.test(joined)) return true
  return words.every((w) => ['hi', 'hello', 'hey', 'yo', 'there', 'greetings'].includes(w))
}

/** Kept small and visible: the chip text discuss() would not open on its own thread. */
const SINE_PHRASES: Readonly<Record<string, string>> = {
  [en['lesson.offline.chip.start']]: 'Explain sine from scratch',
}

/** The script reads English: the words of a chip in the language on screen stand for its English ones. */
function inEnglish(message: string): string {
  const key = Object.values(CHIP_KEYS).find((k) => t(k) === message)
  return key ? en[key] : message
}

/** Whole degrees within one turn; odd values wrap, as a circle closes on itself. */
function wholeDegrees(v: number | null | undefined): number | null {
  if (typeof v !== 'number' || !Number.isFinite(v)) return null
  const d = Math.round(v)
  return d >= 0 && d <= 360 ? d : ((d % 360) + 360) % 360
}

/** The reply's picture as the block the chat shows on the wheel. */
function sceneBlock(model: ModelSpec, current: number): SceneBlock {
  const start = wholeDegrees(model.start)
  const target = wholeDegrees(model.target)
  const marks = model.marks.map(wholeDegrees).filter((v): v is number => v !== null).slice(0, 8)
  // Studio shows a comparison at its first angle (start); the same state names the screen here.
  const at = start !== null && target !== null ? start : (target ?? start ?? wholeDegrees(current) ?? 0)
  return {
    kind: 'scene_update',
    scene: 'unit_circle',
    params: [at],
    lens: model.lens,
    ...(start !== null ? { start } : {}),
    ...(target !== null ? { target } : {}),
    marks,
  }
}

/** The six non-sine topics: a few intents read from the learner's lower-cased words. */
function simpleReply(message: string, c: OfflineContext, memory: Memory): OfflineReply {
  const s = message.toLowerCase()
  if (/from\s+the\s+beginning|\bexplain\w*\b|\bwhy\b/.test(s)) {
    return { intent: 'explain', text: c.topic.explain, memory, scene: null, task: false }
  }
  if (/what\s+does\s+it\s+show|\bnow\b|\bvalues?\b/.test(s)) {
    const cue = t(`lesson.cue.${c.topic.id}`)
    return { intent: 'reading', text: `${t('lesson.offline.reading', { readout: c.readout })} ${cue}`, memory, scene: null, task: false }
  }
  if (/what\s+should\s+i\s+try|\bexplor\w*\b/.test(s)) {
    return { intent: 'explore', text: t(`lesson.cue.${c.topic.id}`), memory, scene: null, task: false }
  }
  if (/\btasks?\b|\bpracti[cs]\w*\b|\bquiz\w*\b|\bcheck\w*\b/.test(s)) {
    return { intent: 'task', text: t('lesson.offline.task'), memory, scene: null, task: true }
  }
  return { intent: 'unknown', text: t('lesson.offline.unknown'), memory, scene: null, task: false }
}

export function offlineReply(text: string, c: OfflineContext): OfflineReply {
  // The script reads at most MAX_MESSAGE characters, as the Studio and Talk cut a message.
  const message = inEnglish(text.trim().slice(0, MAX_MESSAGE))
  const memory = copyMemory(c.memory)
  if (nonLatinScript(message)) {
    return { intent: 'language', text: t('lesson.offline.language'), memory, scene: null, task: false }
  }
  if (emptyOrGreeting(message)) {
    return { intent: 'unknown', text: t('lesson.offline.unknown'), memory, scene: null, task: false }
  }
  if (c.topic.id !== 'sine') return simpleReply(message, c, memory)

  const model: ModelSpec | null = c.lens ? { lens: c.lens, start: null, target: null, marks: [], pause: null } : null
  const context: Context = {
    memory,
    angle: c.value,
    model,
    earlier: [...c.earlier],
    facts: c.facts,
  }
  const prompt = SINE_PHRASES[message] ?? message
  const r = discuss(prompt, context, null)
  const task = r.action === 'check'
  return {
    intent: r.intent,
    // The dialogue announces a sign question; here the open task of the core may be any other.
    text: task ? t('lesson.offline.task') : r.text,
    memory: copyMemory(r.memory),
    scene: r.model ? sceneBlock(r.model, c.value) : null,
    task,
  }
}

const CHIP_KEYS = {
  start: 'lesson.offline.chip.start',
  negative: 'lesson.offline.chip.negative',
  turn: 'lesson.offline.chip.turn',
  same: 'lesson.offline.chip.same',
  cosine: 'lesson.offline.chip.cosine',
  reading: 'lesson.offline.chip.reading',
  explore: 'lesson.offline.chip.explore',
  task: 'lesson.offline.chip.task',
} as const

type ChipId = keyof typeof CHIP_KEYS

const CHIP_ORDER: Record<Topic['id'], readonly ChipId[]> = {
  sine: ['start', 'negative', 'turn', 'same', 'cosine', 'task'],
  parabola: ['start', 'reading', 'explore', 'task'],
  slope: ['start', 'reading', 'explore', 'task'],
  harmonic: ['start', 'reading', 'explore', 'task'],
  ohm: ['start', 'reading', 'explore', 'task'],
  'binary-search': ['start', 'reading', 'explore', 'task'],
  'powers-of-two': ['start', 'reading', 'explore', 'task'],
}

/** Which chip the last reply answered, from the intent of that reply. */
const SINE_ASKED: Readonly<Record<string, ChipId>> = {
  simple: 'start',
  sign: 'negative',
  wave: 'turn',
  pair: 'same',
  cosine: 'cosine',
  try: 'task',
}

const OTHER_ASKED: Readonly<Record<string, ChipId>> = {
  explain: 'start',
  start: 'start',
  reading: 'reading',
  explore: 'explore',
  task: 'task',
}

/** Questions that fit now; `last` is the intent of the last reply (null before the first). */
export function offlineChips(topic: Topic, last: string | null): OfflineChip[] {
  const all = CHIP_ORDER[topic.id] ?? []
  const asked = last ? ((topic.id === 'sine' ? SINE_ASKED : OTHER_ASKED)[last] ?? null) : null
  const rest = all.filter((id) => id !== asked)
  const task: ChipId[] = rest.includes('task') ? ['task'] : []
  const picked = [...rest.filter((id) => id !== 'task').slice(0, 4 - task.length), ...task]
  return picked.map((id) => ({ id, label: t(CHIP_KEYS[id]) }))
}

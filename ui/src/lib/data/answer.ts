// What a learner has entered for one task or item, per answer kind (core `InputSpec`), and
// the wire `Answer` built from it. Building only reads the input (a number, a key, an
// order); whether it is right is decided by atlas-core alone.
import { stripMarks } from '../ui/meaning'
import { t } from '../i18n'
import type { Answer, InputSpec, SceneState } from '../bridge/wire'
import { formatAnswer } from './numbers'

export interface AnswerDraft {
  /** Numeric, integer and expression input. */
  text: string
  /** Choice by key, or by index (`"0"`, `"1"`, ...) for `choice_index`. */
  key: string | null
  /** Multi-select keys. */
  keys: string[]
  /** Sequence keys in the learner's order. */
  order: string[]
  bool: boolean | null
}

export function emptyDraft(spec: InputSpec): AnswerDraft {
  return { text: '', key: null, keys: [], order: spec.kind === 'sequence' ? spec.items.map((i) => i.key) : [], bool: null }
}

/** Why an answer cannot be sent yet (catalog keys without parameters). */
export type AnswerProblem = 'error.answer.empty' | 'error.answer.number' | 'error.answer.whole' | 'error.answer.choose'

export type Built = { ok: true; answer: Answer } | { ok: false; error: AnswerProblem }

/** A text without a digit is no number; every other form is the core's to read. */
const DIGIT = /\d/

/** The answer to send, or why it cannot be sent yet. `scene` is the scene the learner set. */
export function buildAnswer(spec: InputSpec, d: AnswerDraft, scene: SceneState | null = null): Built {
  switch (spec.kind) {
    case 'scene':
      return scene ? { ok: true, answer: { kind: scene.kind, values: [...scene.values] } } : { ok: false, error: 'error.answer.empty' }
    case 'choice_index':
      return d.key === null ? { ok: false, error: 'error.answer.empty' } : { ok: true, answer: { kind: 'choice', index: Number(d.key) } }
    case 'choice':
      return d.key === null ? { ok: false, error: 'error.answer.empty' } : { ok: true, answer: { kind: 'choice', key: d.key } }
    case 'boolean':
      return d.bool === null ? { ok: false, error: 'error.answer.empty' } : { ok: true, answer: { kind: 'boolean', value: d.bool } }
    case 'multi_select':
      return d.keys.length ? { ok: true, answer: { kind: 'multi_select', keys: [...d.keys] } } : { ok: false, error: 'error.answer.choose' }
    case 'sequence':
      return { ok: true, answer: { kind: 'sequence', keys: [...d.order] } }
    case 'expression':
      // Sent as typed: the core says where it cannot be read.
      return d.text.trim() ? { ok: true, answer: { kind: 'expression', text: d.text.trim() } } : { ok: false, error: 'error.answer.empty' }
    case 'text': {
      // One line without the spaces around it (a pasted tab is a space); the rest is the core's to judge.
      const text = d.text.replace(/[\t\n\r]+/g, ' ').trim()
      return text ? { ok: true, answer: { kind: 'text', text } } : { ok: false, error: 'error.answer.empty' }
    }
    case 'numeric':
      return DIGIT.test(d.text) ? { ok: true, answer: { kind: 'numeric', text: d.text.trim() } } : { ok: false, error: 'error.answer.number' }
    case 'integer':
      return DIGIT.test(d.text) ? { ok: true, answer: { kind: 'integer', text: d.text.trim() } } : { ok: false, error: 'error.answer.whole' }
    case 'composite':
      // Families of schema 3 only; no screen offers this control yet.
      return { ok: false, error: 'error.answer.empty' }
  }
}

/** The draft as the text a paused assessment keeps (`run_pending_save`). */
export function draftToText(d: AnswerDraft): string {
  return JSON.stringify(d)
}

/** The draft of a resumed item; anything unreadable starts empty. */
export function draftFromText(spec: InputSpec, text: string): AnswerDraft {
  const base = emptyDraft(spec)
  if (!text) return base
  try {
    const v = JSON.parse(text) as Partial<AnswerDraft>
    const keys = new Set(spec.kind === 'sequence' ? spec.items.map((i) => i.key) : [])
    const order = Array.isArray(v.order) && v.order.length === keys.size && v.order.every((k) => keys.has(k)) ? v.order : base.order
    return {
      text: typeof v.text === 'string' ? v.text : '',
      key: typeof v.key === 'string' ? v.key : null,
      keys: Array.isArray(v.keys) ? v.keys.filter((k): k is string => typeof k === 'string') : [],
      order,
      bool: typeof v.bool === 'boolean' ? v.bool : null,
    }
  } catch {
    return { ...base, text }
  }
}

type Option = { key: string; text: string }

/** Name and unit of a topic's explorer parameter (the slider), as the lesson shows it. */
export interface SceneParam {
  symbol: string
  unit: string
}

/**
 * Scene values as the explorer names them. The packs keep the line as [2m, b] and the
 * parabola as [2a, h, k] (whole numbers); the learner sets m, b, h and k.
 */
export function sceneText(topic: string | undefined, values: readonly number[], param?: SceneParam): string {
  const f = formatAnswer
  if (topic === 'parabola' && values.length === 3) return `h = ${f(values[1])} · k = ${f(values[2])}`
  if (topic === 'slope' && values.length === 2) return `m = ${f(values[0] / 2)} · b = ${f(values[1])}`
  if (param && values.length === 1) return `${param.symbol} = ${f(values[0])}${param.unit}`
  return values.map(f).join(', ')
}

/** Options or items of an answer key (core `Expected`), to name the keys of an answer. */
function expectedOptions(e: unknown): Option[] {
  const x = (e ?? {}) as Record<string, unknown>
  return (Array.isArray(x.options) ? x.options : Array.isArray(x.items) ? x.items : []) as Option[]
}

/** Where a scene answer comes from: the topic of its explorer and the slider's name. */
export interface SceneContext {
  topic?: string
  param?: SceneParam
}

/** A submitted answer as the learner reads it back (recap, attempts). */
export function describeAnswer(a: Answer, spec?: InputSpec | Option[], scene: SceneContext = {}): string {
  const opts: Option[] = Array.isArray(spec)
    ? spec
    : spec && (spec.kind === 'choice' || spec.kind === 'multi_select')
      ? spec.options
      : spec?.kind === 'sequence'
        ? spec.items
        : []
  const label = (key: string) => stripMarks(opts.find((o) => o.key === key)?.text ?? key)
  switch (a.kind) {
    case 'choice':
      return 'key' in a ? label(a.key) : String(a.index + 1)
    case 'numeric':
    case 'integer':
      // Not read by the core yet: as typed, with the typographic minus.
      return 'text' in a ? a.text.replace(/^-/, '−') : formatAnswer(a.value)
    case 'boolean':
      return a.value ? t('common.answer.true') : t('common.answer.false')
    case 'multi_select':
    case 'sequence':
      return a.keys.map(label).join(a.kind === 'sequence' ? ' → ' : ', ')
    case 'expression':
    case 'text':
      return a.text
    case 'unknown':
      return t('common.answer.unknown')
    case 'composite':
      return Object.values(a.parts)
        .map((part) => describeAnswer(part, undefined, scene))
        .join(', ')
    default:
      return sceneText(scene.topic, a.values, scene.param)
  }
}

/** The learner's answer in a finished run, its keys named by the options of the answer key. */
export function givenText(a: Answer, expected: unknown, scene: SceneContext = {}): string {
  return describeAnswer(a, expectedOptions(expected), scene)
}

/** The answer key of a finished assessment item (core `Expected`) as the learner reads it. */
export function expectedText(e: unknown, scene: SceneContext = {}): string {
  const x = (e ?? {}) as Record<string, unknown>
  const opts = expectedOptions(e)
  const label = (k: unknown) => stripMarks(opts.find((o) => o.key === k)?.text ?? String(k))
  switch (x.kind) {
    case 'scene': {
      const g = x.goal as { values?: number[] } | undefined
      return sceneText(scene.topic, g?.values ?? [], scene.param)
    }
    case 'choice':
      return typeof x.correct === 'number' ? String(x.correct + 1) : label(x.correct)
    case 'keyed_choice':
      return label(x.correct)
    case 'numeric':
    case 'integer':
      return typeof x.value === 'number' ? formatAnswer(x.value) + (typeof x.unit === 'string' ? ` ${x.unit}` : '') : ''
    case 'boolean':
      return x.value ? t('common.answer.true') : t('common.answer.false')
    case 'multi_select':
      return (Array.isArray(x.correct) ? x.correct : []).map(label).join(', ')
    case 'sequence':
      return (Array.isArray(x.order) ? x.order : []).map(label).join(' → ')
    case 'expression':
      return typeof x.expr === 'string' ? x.expr : ''
    case 'text':
      return Array.isArray(x.accept) && typeof x.accept[0] === 'string' ? x.accept[0] : ''
    default:
      return ''
  }
}

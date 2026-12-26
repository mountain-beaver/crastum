// Number and readout formatting for lesson scenes (D35): at most three decimals, no trailing
// zeros, the typographic minus U+2212 and the same symbols in the readout, the table and the plot.
import type { Feedback, InputSpec, Receipt } from '../../lib/bridge/wire'
import type { SceneSpec, SceneState, TopicId } from '../../lib/demo'
import { formatNumber, t } from '../../lib/i18n'

const MINUS = '−'

/** Learner names of the core's scene parameters (feedback and hints). */
export const SYMBOL: Record<string, string> = { angle_deg: 'θ', phase_deg: 'φ', a2: 'a', h: 'h', k: 'k', m2: 'm', b: 'b', volts: 'U', steps: 'n', bits: 'n' }

/** The next step after a wrong answer without a known misconception (core `Feedback`). */
export function wrongText(f: Feedback | null, input?: InputSpec): string {
  // "I don't know" is no mistake: the right answer beside it says all there is.
  if (f?.kind === 'not_known') return ''
  // A typed word is never a sum: no advice about calculations for it.
  if (input?.kind === 'text' && (!f || f.kind === 'wrong_value'))
    return t(input.lang ? 'lesson.feedback.wrongForm' : 'lesson.feedback.wrongWords')
  switch (f?.kind) {
    case 'check_parameter':
      return t('lesson.feedback.checkParameter', { param: SYMBOL[f.param] ?? f.param })
    case 'check_position':
      // The core counts positions from 1 already.
      return t('lesson.feedback.checkPosition', { n: f.position })
    case 'wrong_choice':
      return t('lesson.feedback.wrongChoice')
    default:
      return t('lesson.feedback.wrongValue')
  }
}

/**
 * What follows "Not correct." where help is allowed: the core's repair of a known mistake, else
 * the parameter or the position to look at, else that the mistake is not a known one and what to do,
 * in the words of the newer lessons. Never call it for a run without help.
 */
export function wrongReason(r: Receipt | null | undefined, input?: InputSpec): string | null {
  if (r?.correct !== false) return null
  if (r.misconception) return r.misconception.repair
  const kind = r.feedback?.kind
  if (kind === 'check_parameter' || kind === 'check_position') return wrongText(r.feedback)
  if (input?.kind === 'text') return wrongText(r.feedback, input)
  return t(kind === 'wrong_choice' ? 'course.task.wrongChoice' : 'course.task.wrongValue')
}

/** The decimal mark of the language on screen. */
export const decimalMark = (): string => formatNumber(0.5).charAt(1)

/** `0.819` (`0,819`), `−4`, `16`; `0` instead of `−0` or `-0.0001`. */
export function num(n: number, decimals = 3): string {
  if (!Number.isFinite(n)) return '–'
  const f = 10 ** decimals
  const r = Math.round(Math.abs(n) * f) / f
  if (r === 0) return '0'
  return (n < 0 ? MINUS : '') + String(r).replace('.', decimalMark())
}

/** The slider value rounded to its step (the readout and the table show this value). */
export function snap(v: number, step: number, min: number, max: number): number {
  const s = Math.round((v - min) / step) * step + min
  return Math.min(max, Math.max(min, Number(s.toFixed(6))))
}

export interface Readout {
  /** `θ = 55°` */
  param: string
  /** `sin θ = 0.819` or `V = (−1, 0)` */
  output: string
}

export function point(x: number, y: number): string {
  return `(${num(x)}${decimalMark() === ',' ? ';' : ','} ${num(y)})`
}

/** The name of a topic's model. The line of the slope topic keeps the b a task gave it, so the name says it. */
export function sceneTitle(topic: TopicId, b: number): string {
  if (topic !== 'slope' || b === 0) return t(`lab.scene.${topic}`)
  return t('lab.scene.slopeShifted', { b: `${b < 0 ? MINUS : '+'} ${num(Math.abs(b))}` })
}

/** `b` is what the slope model adds to the line beside its slider; 0 elsewhere. */
export function readout(spec: SceneSpec, state: SceneState, b = 0): Readout {
  const added = b === 0 ? '' : `${decimalMark() === ',' ? ';' : ','} b = ${num(b)}`
  const param = `${spec.param.symbol} = ${num(state.value)}${spec.param.unit}${added}`
  const value = spec.output.form === 'point' ? point(state.point.x, state.point.y) : num(state.output) + spec.output.unit
  return { param, output: `${spec.output.symbol} = ${value}` }
}

/** One line: `θ = 55° · sin θ = 0.819` (the scene readout, attachments and the request JSON). */
export function readoutLine(spec: SceneSpec, state: SceneState, b = 0): string {
  const r = readout(spec, state, b)
  return `${r.param} · ${r.output}`
}

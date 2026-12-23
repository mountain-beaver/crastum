// Number and readout formatting for lesson scenes (D35): at most three decimals, no trailing
// zeros, the typographic minus U+2212 and the same symbols in the readout, the table and the plot.
import type { Feedback } from '../../lib/bridge/wire'
import type { SceneSpec, SceneState } from '../../lib/demo'
import { t } from '../../lib/i18n'

const MINUS = '−'

/** Learner names of the core's scene parameters (feedback and hints). */
export const SYMBOL: Record<string, string> = { angle_deg: 'θ', phase_deg: 'φ', a2: 'a', h: 'h', k: 'k', m2: 'm', b: 'b', volts: 'U', steps: 'n', bits: 'n' }

/** The next step after a wrong answer without a known misconception (core `Feedback`). */
export function wrongText(f: Feedback | null): string {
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

/** `0.819`, `−4`, `16`; `0` instead of `−0` or `-0.0001`. */
export function num(n: number, decimals = 3): string {
  if (!Number.isFinite(n)) return '–'
  const f = 10 ** decimals
  const r = Math.round(Math.abs(n) * f) / f
  if (r === 0) return '0'
  return (n < 0 ? MINUS : '') + String(r)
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
  return `(${num(x)}, ${num(y)})`
}

export function readout(spec: SceneSpec, state: SceneState): Readout {
  const param = `${spec.param.symbol} = ${num(state.value)}${spec.param.unit}`
  const value = spec.output.form === 'point' ? point(state.point.x, state.point.y) : num(state.output) + spec.output.unit
  return { param, output: `${spec.output.symbol} = ${value}` }
}

/** One line: `θ = 55° · sin θ = 0.819` (the scene readout, attachments and the request JSON). */
export function readoutLine(spec: SceneSpec, state: SceneState): string {
  const r = readout(spec, state)
  return `${r.param} · ${r.output}`
}

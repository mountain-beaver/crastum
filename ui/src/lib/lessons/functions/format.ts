// How the rules of this lesson are written, in the language on screen.
import { short } from '../kit/format'
import { STEPS, back, type Step } from './math'

/** "+ 2", "− 2" or "+ 0": what is added. */
export const added = (v: number) => `${v < 0 ? '−' : '+'} ${short(Math.abs(v))}`
/** The input of the old rule: "x", "x − 2" or "x + 2". */
export const inside = (v: number) => (v === 0 ? 'x' : `x ${added(v)}`)
export const ruleOf = (inner: number, outer: number) => `f(${inside(inner)})${outer === 0 ? '' : ` ${added(outer)}`}`
/** "(5 − 1) / 2 = 2": the way back from y, step by step. */
export function wayBack(chain: readonly Step[], y: number): string {
  if (!chain.length) return '?'
  const sum = chain.reduce((text, step, i) => `${i ? `(${text})` : text} ${STEPS[step].sign}`, short(y))
  return `${sum} = ${short(back(chain, y))}`
}

// The three machines of the lesson. Pure.
import type { Span } from '../kit/view'

/** The hill: the rule of the machine for most of the lesson. */
export const hill = (x: number) => 4 - x * x
/** The window of the hill; the vertical axis stands left of the middle, the readout right of it. */
export const HILL_X: Span = [-4.8, 7.2]
export const HILL_Y: Span = [-6, 10.5]
/** The answer the learner looks for, and the two inputs that give it. */
export const SOUGHT = 3
export const PAIR = [-1, 1] as const
/** A new machine: `inner` is added to the input, `outer` to the answer of the old one. */
export const changed = (inner: number, outer: number) => (x: number) => hill(x + inner) + outer
export const TARGET = { inner: 2, outer: -2 } as const

/** The circle of the third machine. */
export const RADIUS = 3
/** The answers an input gets from what is left of the circle above the height `cut`. */
export function answers(x: number, cut: number): number[] {
  if (Math.abs(x) > RADIUS + 1e-9) return []
  const h = Math.sqrt(Math.max(0, RADIUS * RADIUS - x * x))
  const both = h < 1e-9 ? [0] : [h, -h]
  return both.filter((y) => y >= cut - 1e-9)
}
/** With a cut below the middle, inputs at least this far from zero have two answers. */
export const doubleFrom = (cut: number) => (cut < 0 ? Math.sqrt(Math.max(0, RADIUS * RADIUS - cut * cut)) : RADIUS)

export type Step = 'minus' | 'plus' | 'double' | 'halve'
export const STEPS: Readonly<Record<Step, { run: (v: number) => number; sign: string }>> = {
  minus: { run: (v) => v - 1, sign: '− 1' },
  plus: { run: (v) => v + 1, sign: '+ 1' },
  double: { run: (v) => v * 2, sign: '× 2' },
  halve: { run: (v) => v / 2, sign: '/ 2' },
}
/** The machine to be undone: double, then add one. */
export const forward = (x: number) => 2 * x + 1
export const back = (chain: readonly Step[], y: number) => chain.reduce((v, step) => STEPS[step].run(v), y)
/** Whether a chain gives every input back. */
export const undoes = (chain: readonly Step[]) => chain.length > 0 && [-2, 0, 3].every((x) => Math.abs(back(chain, forward(x)) - x) < 1e-9)

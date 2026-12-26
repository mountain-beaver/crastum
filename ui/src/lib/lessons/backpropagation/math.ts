// The tiny networks of the lesson: forward runs, the slopes found backwards and the slopes found by
// nudging. Pure; the numbers of the tasks are apart (checks.ts).

/** The one example: its input and the answer it should give. */
export const X = 2
export const TARGET = 4
/** How far a knob is moved to see what the loss does. */
export const NUDGE = 0.001

export interface Knobs {
  w1: number
  b: number
  w2: number
}

export type Knob = keyof Knobs
export const KNOBS: readonly Knob[] = ['w1', 'b', 'w2']
export const BEGIN: Knobs = { w1: 1.5, b: -1, w2: 0.5 }

export interface Run {
  a: number
  h: number
  y: number
  loss: number
}

export const relu = (a: number): number => Math.max(0, a)

/** a = w1·x + b, h = ReLU(a), y = w2·h, loss = (y − target)². */
export function forward({ w1, b, w2 }: Knobs): Run {
  const a = w1 * X + b
  const h = relu(a)
  const y = w2 * h
  return { a, h, y, loss: (y - TARGET) ** 2 }
}

/** The places a slope is found for, in the order of the way back. */
export type Slot = 'y' | 'w2' | 'h' | 'a' | 'w1' | 'b'
export const ORDER: readonly Slot[] = ['y', 'w2', 'h', 'a', 'w1', 'b']

/** One pass from the end: each slope is an earlier one times the rate of one operation. */
export function backward(knobs: Knobs): Record<Slot, number> {
  const run = forward(knobs)
  const y = 2 * (run.y - TARGET)
  const h = y * knobs.w2
  const a = run.a > 0 ? h : 0
  // `|| 0`: a closed bend gives 0, never -0.
  return { y, w2: y * run.h || 0, h, a, w1: a * X || 0, b: a }
}

/** The slope of one knob found the plain way: move it a little and run everything again. */
export function nudge(knobs: Knobs, knob: Knob): { loss: number; slope: number } {
  const loss = forward({ ...knobs, [knob]: knobs[knob] + NUDGE }).loss
  return { loss, slope: (loss - forward(knobs).loss) / NUDGE }
}

/** The knob whose slope is largest in size. */
export function strongest(knobs: Knobs): Knob {
  const slopes = backward(knobs)
  return KNOBS.reduce((a, b) => (Math.abs(slopes[b]) > Math.abs(slopes[a]) ? b : a))
}

/** What the learner multiplies by at each step back: two numbers to choose from, one of them right. */
export interface Choice {
  /** The name shown before the number: a letter, or nothing for the plain 1. */
  name: 'end' | 'square' | 'h' | 'w2' | 'one' | 'a' | 'x' | 'w1' | 'b'
  value: number
}

export interface Step {
  slot: Slot
  choices: readonly [Choice, Choice]
  right: 0 | 1
}

export function steps(knobs: Knobs): readonly Step[] {
  const { a, h, y, loss } = forward(knobs)
  const { w1, b, w2 } = knobs
  const one: Choice = { name: 'one', value: 1 }
  const rates: readonly [Choice, Choice] = [{ name: 'h', value: h }, { name: 'w2', value: w2 }]
  return [
    { slot: 'y', choices: [{ name: 'square', value: loss }, { name: 'end', value: 2 * (y - TARGET) }], right: 1 },
    { slot: 'w2', choices: rates, right: 0 },
    { slot: 'h', choices: rates, right: 1 },
    { slot: 'a', choices: [one, { name: 'a', value: a }], right: 0 },
    { slot: 'w1', choices: [{ name: 'w1', value: w1 }, { name: 'x', value: X }], right: 1 },
    { slot: 'b', choices: [one, { name: 'b', value: b }], right: 0 },
  ]
}

// ------------------------------------------------------------------ two roads from one number

export const FORK = { h: 2, w2: 0.5, w3: 1 } as const

/** y = w2·h + w3·h: the slope of h is the sum of what comes back along both roads. */
export function fork(w3: number) {
  const { h, w2 } = FORK
  const p = w2 * h
  const q = w3 * h
  const y = p + q
  const dy = 2 * (y - TARGET)
  return { p, q, y, loss: (y - TARGET) ** 2, dy, viaP: dy * w2, viaQ: dy * w3, dh: dy * w2 + dy * w3 }
}

// ------------------------------------------------------------------ a long chain

export const LINKS = 10

/** The slope k links before the end, when every link has the same local rate and the end has slope 1. */
export const after = (rate: number, k: number): number => rate ** k

/** The far start still gets between a half and twice what the end has. */
export const survives = (rate: number): boolean => after(rate, LINKS) >= 0.5 && after(rate, LINKS) <= 2

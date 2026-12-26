// A thousand people, a condition and a test, all invented. Counts are whole people, and every
// share on screen is taken from those counts, so the picture and the number always agree. Pure.
import { seeded } from '../probability/math'

export const PEOPLE = 1000

/** `rare`: how many of 1000 have it. `miss` and `alarm`: how many of 100 the test gets wrong. */
export interface Knobs {
  rare: number
  miss: number
  alarm: number
}

export interface Counts {
  sick: number
  /** Have it, and the test says so. */
  found: number
  missed: number
  /** Do not have it, and the test says they do. */
  false: number
  clear: number
}

export function counts({ rare, miss, alarm }: Knobs): Counts {
  const found = Math.round((rare * (100 - miss)) / 100)
  const falseAlarms = Math.round(((PEOPLE - rare) * alarm) / 100)
  return { sick: rare, found, missed: rare - found, false: falseAlarms, clear: PEOPLE - rare - falseAlarms }
}

/** A second test of the positive ones only, with errors of its own. */
export function again(first: Counts, { miss, alarm }: Knobs) {
  return { found: Math.round((first.found * (100 - miss)) / 100), false: Math.round((first.false * alarm) / 100) }
}

/** Share of the positive ones who have it. */
export const real = (found: number, falseAlarms: number) => (found + falseAlarms > 0 ? found / (found + falseAlarms) : 0)

/** Bayes' rule for one positive result: from the chance before to the chance after. */
export const posterior = (prior: number, catches: number, alarm: number) => (prior * catches) / (prior * catches + (1 - prior) * alarm)

/**
 * Where each person without the condition stands in the untested crowd: false alarms are the first
 * healthy ones in counting, and the shuffle scatters them, since nobody can see them in advance.
 */
export function shuffled(n: number): number[] {
  const next = seeded(11)
  const order = Array.from({ length: n }, (_, i) => i)
  for (let i = n - 1; i > 0; i--) {
    const j = Math.floor(next() * (i + 1))
    ;[order[i], order[j]] = [order[j], order[i]]
  }
  return order
}

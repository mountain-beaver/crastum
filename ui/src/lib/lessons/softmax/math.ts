// Softmax with a temperature, and a word taken from the shares by a number between 0 and 1. Pure.
import { seeded } from '../probability/math'

/** Shares proportional to e^(score / T). They are positive and add up to one. */
export function softmax(scores: readonly number[], temperature = 1): number[] {
  // Measured from the largest score, so that no power is too large to hold.
  const top = Math.max(...scores)
  const weights = scores.map((s) => Math.exp((s - top) / temperature))
  const sum = weights.reduce((a, b) => a + b, 0)
  return weights.map((w) => w / sum)
}

/** The part of the whole bar (laid end to end in order) that holds the point u. */
export function partAt(shares: readonly number[], u: number): number {
  let end = 0
  for (let i = 0; i < shares.length - 1; i++) {
    end += shares[i]
    if (u < end) return i
  }
  return shares.length - 1
}

/** `n` points thrown on the whole bar, the same ones for the same seed. */
export function throws(seed: number, n: number): number[] {
  const next = seeded(seed)
  return Array.from({ length: n }, () => next())
}

/** How many of the points fell into each part. */
export function tally(shares: readonly number[], points: readonly number[]): number[] {
  const counts = shares.map(() => 0)
  for (const u of points) counts[partAt(shares, u)]++
  return counts
}

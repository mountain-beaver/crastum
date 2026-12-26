// The work of the small algorithms of the lesson, counted as the model draws it, and the places
// of its drawings. Pure; the numbers of the tasks are worked out apart (checks.ts).
import type { Box } from '../kit/view'

/** Looks a search in a row in no order needs when the name stands at place `at` (from 1). */
export const looks = (n: number, at: number): number => Math.min(n, Math.max(1, at))

/** Comparisons when every name meets every other one once. */
export const pairs = (n: number): number => (n * (n - 1)) / 2

/** What is left of a sorted list after each question, the whole list first. */
export function halves(n: number): number[] {
  const out = [n]
  while (out[out.length - 1] > 1) out.push(Math.ceil(out[out.length - 1] / 2))
  return out
}

/** The two programs of one section: a hundred chores for every name, or every name with every name. */
export const hundredfold = (n: number): number => 100 * n
export const squared = (n: number): number => n * n

/**
 * The same n numbers in the same mixed order every time; n is a power of two. Triangular numbers
 * take every remainder of a power of two once, and unlike equal steps they leave no sorted runs.
 */
export const mixed = (n: number): number[] => Array.from({ length: n }, (_, i) => (((i * (i + 1)) / 2) * 13 + 7) % n)

/** The row after `round` rounds of merge sort: every run of 2^round neighbours is in order. */
export function merged(values: readonly number[], round: number): number[] {
  const run = 2 ** round
  const out: number[] = []
  for (let i = 0; i < values.length; i += run) out.push(...values.slice(i, i + run).sort((a, b) => a - b))
  return out
}

/** A stage this low holds the number beside the drawing or in one short line above it. */
export const isCompact = (box: Box): boolean => box.height < 420

/** Room for the largest square of the stage: on a low one it stands to the right of the number. */
export function squareArea(box: Box): { left: number; top: number; size: number } {
  if (isCompact(box)) {
    const size = Math.max(40, Math.min(box.height - 34, box.width - 134))
    return { left: box.width - size - 14, top: 28, size }
  }
  const head = 130
  const size = Math.max(40, Math.min(box.height - head - 40, box.width - 96))
  return { left: (box.width - size) / 2, top: head + (box.height - head - size) / 2, size }
}

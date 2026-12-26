// Doubling against adding, the question turned round, a ruler of doublings and the base e. Pure.

/** The day the pond is full. */
export const FULL_DAY = 30
/** How much of the pond is covered on a day, from 0 to 1. */
export const covered = (day: number) => Math.min(1, 2 ** (day - FULL_DAY))

/** What the straight line may gain per day. */
export const STEPS_PER_DAY = [10, 100, 1000] as const
export const doubled = (day: number) => 2 ** day
/** The first day on which doubling is ahead of a line that gains `step` a day. */
export function firstAhead(step: number): number {
  let day = 1
  while (doubled(day) <= step * day) day++
  return day
}

export const log2 = (a: number) => Math.log2(a)
/** The number whose logarithm the learner starts from, and how many doublings farther to go. */
export const FROM = 5
export const MORE = 3
export const SOUGHT = FROM * 2 ** MORE

/** Marks of the ruler: the same length for every doubling. */
export const MARKS = [1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128] as const
export const RULER_END = 128
/** The question put to the ruler: how many times one number is the other. */
export const SMALL = 12
export const BIG = 96

/** Slope of b to the x, divided by its height: the same at every point. */
export const slopePerHeight = (base: number) => Math.log(base)
/** Whether the two are the same to the two digits the model shows. */
export const isNatural = (base: number) => Math.abs(slopePerHeight(base) - 1) < 0.005

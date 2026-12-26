// One number for how wrong one prediction is for several true answers, counted two ways. Pure.
// The answers are invented for the lesson; the numbers of the tasks are apart (checks.ts).

/** Minutes of five bus rides. */
export const ANSWERS: readonly number[] = [9, 11, 12, 16, 27]
/** The one that can be dragged far away. */
export const WILD = 4

export const squared = (answers: readonly number[], p: number) => answers.reduce((s, a) => s + (a - p) ** 2, 0)
export const absolute = (answers: readonly number[], p: number) => answers.reduce((s, a) => s + Math.abs(a - p), 0)

export const mean = (answers: readonly number[]) => answers.reduce((s, a) => s + a, 0) / answers.length

/** The middle one by size; of an even number, halfway between the two middle ones. */
export function median(answers: readonly number[]): number {
  const sorted = [...answers].sort((a, b) => a - b)
  const i = Math.floor(sorted.length / 2)
  return sorted.length % 2 ? sorted[i] : (sorted[i - 1] + sorted[i]) / 2
}

/**
 * Which squares get their area written: on each side the largest, then every one whose corner is at
 * least `apart` pixels from the last written, so that numbers never pile up.
 */
export function labelled(answers: readonly number[], p: number, unit: number, apart = 18): number[] {
  return [-1, 1].flatMap((side) => {
    let last = Infinity
    return answers
      .filter((a) => Math.sign(a - p) === side)
      .sort((a, b) => Math.abs(b - p) - Math.abs(a - p))
      .filter((a) => {
        const px = Math.abs(a - p) * unit
        if (px < 30 || last - px < apart) return false
        last = px
        return true
      })
  })
}

/** How long the misses on each side of the prediction are together, and how many answers there are. */
export function sides(answers: readonly number[], p: number) {
  const left = answers.filter((a) => a < p)
  const right = answers.filter((a) => a > p)
  return { left: absolute(left, p), right: absolute(right, p), fewer: left.length, more: right.length }
}

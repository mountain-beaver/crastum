// Chance of the lesson: a seeded generator (so every scene is repeatable), the two records of the
// opening, the tack, and the counts behind each picture. Pure.

/** mulberry32: a small repeatable generator of numbers in [0, 1). It only imitates chance. */
export function seeded(seed: number): () => number {
  let a = seed
  return () => {
    a = (a + 0x6d2b79f5) | 0
    let t = Math.imul(a ^ (a >>> 15), 1 | a)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

/** `n` tries of an event with probability `p`: true where it happened. */
export function series(seed: number, n: number, p: number): boolean[] {
  const next = seeded(seed)
  return Array.from({ length: n }, () => next() < p)
}

// ------------------------------------------------------------------ the two records

export const RECORD = 40
/** From the generator, playing a fair coin. True is heads. */
export const FROM_COIN = series(47, RECORD, 0.5)
/** Made up to look random: it takes turns too eagerly and never gives four alike. */
export const INVENTED = [...'HTHHTHTTHTHHTTHTHTTTHHTHTHHTHTTHHTHTTHHT'].map((c) => c === 'H')

export interface Run {
  from: number
  length: number
}

/** The first of the longest stretches of equal results. */
export function longestRun(record: readonly boolean[]): Run {
  let best: Run = { from: 0, length: 0 }
  let from = 0
  for (let i = 1; i <= record.length; i++) {
    if (i < record.length && record[i] === record[from]) continue
    if (i - from > best.length) best = { from, length: i - from }
    from = i
  }
  return best
}

/** How likely a record of `n` fair tosses holds `k` or more alike in a row (k is at least 2). */
export function runChance(n: number, k: number): number {
  // How likely the record so far ends in a stretch of r, with no stretch of k yet.
  let ends: number[] = Array.from({ length: k }, (_, r) => (r === 1 ? 1 : 0))
  for (let i = 1; i < n; i++) {
    const next = Array.from({ length: k }, () => 0)
    for (let r = 1; r < k; r++) {
      next[1] += ends[r] / 2
      if (r + 1 < k) next[r + 1] += ends[r] / 2
    }
    ends = next
  }
  return 1 - ends.reduce((a, b) => a + b, 0)
}

// ------------------------------------------------------------------ the tack

/** The probability of the model tack. The page never states it: the learner finds it. */
export const TACK = 0.62
export const MOST = 3000
export const TACK_THROWS = series(296, MOST, TACK)
const UP_BY: number[] = [0]
for (const up of TACK_THROWS) UP_BY.push(UP_BY[UP_BY.length - 1] + (up ? 1 : 0))

/** Share of throws with the point up after `n` throws; 0 before the first. */
export const shareAfter = (n: number) => (n > 0 ? UP_BY[n] / n : 0)

// ------------------------------------------------------------------ luck, two dice, areas, tries

/** Share of heads when heads are ahead of tails by `lead` in `tosses` tosses. */
export const leadShare = (tosses: number, lead: number) => 0.5 + lead / (2 * tosses)

/** Cell 0..35 of the table of two dice: the first die is the column, the second the row. */
export const faces = (cell: number) => [(cell % 6) + 1, Math.floor(cell / 6) + 1] as const
export const sumOf = (cell: number) => faces(cell)[0] + faces(cell)[1]
export const CELLS = Array.from({ length: 36 }, (_, i) => i)

/** At least once in `n` independent tries, each with probability `p`. */
export const atLeastOnce = (p: number, n: number) => 1 - (1 - p) ** n
export const SIX = 1 / 6

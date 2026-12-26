// Numbers of the attention pictures, pure. The weights are made up for the picture: a real model
// learns them. Shares are whole hundredths, so that what is on screen always adds up to one.
import { dot, type Vec } from '../vectors/plane'

/** The sentence in pieces: cat, did not fit, in the box, because, it, too, big or small. */
export const PIECES = 7
export const CAT = 0
export const FIT = 1
export const BOX = 2
export const IT = 4
export const SIZE = 6

export type Ending = 'big' | 'small'
/** 0: who is meant; 1: the word before; 2: where. */
export type Head = 0 | 1 | 2
type Table = readonly (readonly number[])[]

/** Hundredths that each word (row) takes from each word, when the whole sentence is in sight. */
const WHO: Table = [
  [55, 25, 5, 3, 5, 2, 5],
  [60, 10, 22, 2, 2, 2, 2],
  [10, 45, 35, 3, 2, 2, 3],
  [10, 30, 15, 25, 5, 5, 10],
  [62, 6, 10, 2, 8, 2, 10],
  [5, 3, 4, 2, 10, 12, 64],
  [55, 10, 8, 2, 15, 6, 4],
]
/** The rows that change with the last word. */
const SMALL: Readonly<Record<number, readonly number[]>> = {
  [BOX]: [8, 40, 40, 3, 2, 2, 5],
  [IT]: [10, 6, 62, 2, 8, 2, 10],
  [SIZE]: [8, 10, 57, 2, 13, 6, 4],
}
const BEFORE: Table = [
  [88, 2, 2, 2, 2, 2, 2],
  [70, 20, 2, 2, 2, 2, 2],
  [2, 70, 20, 2, 2, 2, 2],
  [2, 2, 70, 20, 2, 2, 2],
  [2, 2, 2, 70, 20, 2, 2],
  [2, 2, 2, 2, 70, 20, 2],
  [2, 2, 2, 2, 2, 70, 20],
]
const WHERE: Table = [
  [30, 45, 15, 2, 4, 2, 2],
  [18, 8, 66, 2, 2, 2, 2],
  [5, 55, 30, 2, 3, 2, 3],
  [5, 40, 35, 10, 4, 3, 3],
  [8, 50, 20, 3, 14, 2, 3],
  [3, 10, 5, 2, 10, 60, 10],
  [4, 14, 6, 3, 8, 45, 20],
]

export function row(word: number, ending: Ending, head: Head = 0): readonly number[] {
  if (head === 1) return BEFORE[word]
  if (head === 2) return WHERE[word]
  return (ending === 'small' && SMALL[word]) || WHO[word]
}

/** The word that gives the most. */
export const top = (shares: readonly number[]): number => shares.indexOf(Math.max(...shares))

/** Any positive weights as hundredths that add up to exactly 100 (largest remainder). */
export function hundredths(weights: readonly number[]): number[] {
  const total = weights.reduce((a, b) => a + b, 0)
  const exact = weights.map((w) => (100 * w) / total)
  const out = exact.map((x) => Math.floor(x + 1e-9))
  const order = exact.map((x, i) => [x - out[i], i] as const).sort((a, b) => b[0] - a[0] || a[1] - b[1])
  const left = 100 - out.reduce((a, b) => a + b, 0)
  for (let n = 0; n < left; n++) out[order[n][1]] += 1
  return out
}

/**
 * A model that writes: a word takes only from itself and the words before it. «It» then does not
 * know the last word yet, so it wavers between the two, whatever that word turns out to be.
 */
const UNSURE: readonly number[] = [40, 7, 34, 2, 5, 2, 10]
export function writing(word: number): number[] {
  const all = word === IT ? UNSURE : WHO[word]
  return hundredths(all.map((w, j) => (j <= word ? w : 0)))
}

// ------------------------------------------------------------------ question, label, content

/** The three words that «it» compares its question with. */
export const ASKED = [CAT, BOX, FIT] as const
export const KEYS: readonly Vec[] = [[2, 1], [-1, 2], [-1, -2]]
/** Two made-up traits of the content of each. */
export const VALUES: readonly Vec[] = [[9, 1], [1, 8], [3, 3]]
export const Q_MAX = 2
export const Q_START: Vec = [0.5, 0.5]

export const scores = (q: Vec): number[] => KEYS.map((k) => dot(q, k) || 0)
/** e to the score, then the part of the sum. */
export const softmax = (s: readonly number[]): number[] => {
  const raised = s.map(Math.exp)
  const total = raised.reduce((a, b) => a + b, 0)
  return raised.map((x) => x / total)
}
export const sharesOf = (q: Vec): number[] => hundredths(softmax(scores(q)))
/** The new content: each content counted with its share. */
export function mixOf(shares: readonly number[]): Vec {
  return [0, 1].map((n) => VALUES.reduce((sum, v, i) => sum + (shares[i] / 100) * v[n], 0)) as unknown as Vec
}

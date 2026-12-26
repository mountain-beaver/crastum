// The toy language model of the lesson, pure: nine pieces, two numbers for each, one layer. Its
// numbers were fitted once for the picture; every step on screen is computed from them here.
import { hundredths, softmax } from '../attention/math'
import { add, dot, norm, snap, sub, times, type Vec } from '../vectors/plane'

/** Pieces of the vocabulary: cat, lies, on, sofa, roof, and, sleeps, watches, full stop. */
export const VOCAB = 9
export const END = 8
export const OPENING: readonly number[] = [0, 1, 2]
/** A piece can be chosen from this share up, in hundredths. */
export const LIKELY = 10

/** The numbers of each piece of the vocabulary. */
export const WORDS: readonly Vec[] = [[-2.4, -2.4], [-2.4, 2.4], [1, 0.2], [-0.7, -1.3], [-1.5, -2.4], [-1, 0.4], [0.9, 0.6], [1.2, 1.4], [0, 0]]
/** The numbers of each place in the text. */
export const PLACES: readonly Vec[] = [[0.8, 0], [0.5, 0.6], [-0.1, 0.8], [-0.7, 0.4], [-0.8, -0.3], [-0.3, -0.8], [0.4, -0.7]]
/** What the last piece is compared with at the end, one for each piece of the vocabulary. */
const ENDS: readonly Vec[] = [[-0.3, 1.4], [-0.3, 1.4], [-0.3, 1.4], [0.3, 4], [0.1, 3.4], [-1, -4], [-1.2, 4], [-1.8, 0], [0.9, -1.7]]
/** The small network: two sums, what is below zero thrown away, two sums again. */
const IN: readonly Vec[] = [[0.6, -1.5], [1.3, 0]]
const OUT: readonly Vec[] = [[1.5, 1.1], [0.8, -1.2]]

const tenths = (v: Vec): Vec => [snap(v[0], 0.1), snap(v[1], 0.1)]
export const network = (y: Vec): Vec => {
  const half: Vec = [Math.max(0, dot(IN[0], y)), Math.max(0, dot(IN[1], y))]
  return tenths([dot(OUT[0], half), dot(OUT[1], half)])
}

/** One run of the network over a text: every stage the lesson opens. */
export interface Run {
  /** The numbers of each piece with its place. */
  starts: readonly Vec[]
  /** Hundredths that the last piece takes from each piece. */
  shares: readonly number[]
  /** What attention adds to the last piece, what the network adds after it, and the two results. */
  attention: Vec
  middle: Vec
  added: Vec
  end: Vec
  scores: readonly number[]
  /** Hundredths for each piece of the vocabulary to come next. */
  next: readonly number[]
}

export function run(text: readonly number[]): Run {
  const starts = text.map((w, i) => tenths(add(WORDS[w], PLACES[i])))
  const last = starts[starts.length - 1]
  const shares = hundredths(softmax(starts.map((x) => dot(last, x))))
  // The content a piece hands over is half of its numbers.
  const attention = tenths(starts.reduce<Vec>((sum, x, i) => add(sum, times(shares[i] / 200, x)), [0, 0]))
  const middle = tenths(add(last, attention))
  const added = network(middle)
  const end = tenths(add(middle, added))
  const scores = ENDS.map((o) => snap(dot(end, o), 0.01))
  return { starts, shares, attention, middle, added, end, scores, next: hundredths(softmax(scores)) }
}

/** The pieces of the vocabulary by their share, the largest first. */
export const ranked = (shares: readonly number[]): number[] => shares.map((_, i) => i).sort((a, b) => shares[b] - shares[a] || a - b)

// ------------------------------------------------------------------ why the order is added

/** «five», «minus», «two», «equals»: numbers of their own for this picture. */
export const SUM_WORDS: readonly Vec[] = [[-2, 2], [-0.5, 1.5], [-2, -2], [-1, 0]]
const SUM_PLACES: readonly Vec[] = [[1, 0], [0.5, 0.9], [-0.5, 0.9], [-1, 0]]
/** «Five minus two equals» and «two minus five equals». */
export const ORDERS: readonly (readonly number[])[] = [[0, 1, 2, 3], [2, 1, 0, 3]]

/** The way of the last piece: its own numbers, then what it takes from each piece in turn. */
export function path(text: readonly number[], placed: boolean): Vec[] {
  const starts = text.map((w, i) => (placed ? add(SUM_WORDS[w], SUM_PLACES[i]) : SUM_WORDS[w]))
  const last = starts[starts.length - 1]
  const shares = softmax(starts.map((x) => dot(last, x)))
  return starts.reduce<Vec[]>((way, x, i) => [...way, add(way[i], times(shares[i] / 2, x))], [last])
}
export const endOf = (text: readonly number[], placed: boolean): Vec => path(text, placed)[text.length]
export const apart = (a: Vec, b: Vec): number => norm(sub(a, b))

// ------------------------------------------------------------------ why a layer adds

export const LAYERS = 6
const THREE: readonly Vec[] = [[1.5, 0.5], [-0.5, 1.2], [0.3, -1.2]]

/** One layer of attention over three pieces: its result is added to each, or put in its place. */
function layer(all: readonly Vec[], replace: boolean): Vec[] {
  return all.map((x) => {
    const shares = softmax(all.map((y) => dot(x, y)))
    const taken = all.reduce<Vec>((sum, y, i) => add(sum, times(shares[i], y)), [0, 0])
    return replace ? taken : add(x, times(0.3, taken))
  })
}
/** The three pieces after 0, 1, … `layers` layers. */
export function through(layers: number, replace: boolean): Vec[][] {
  const out: Vec[][] = [[...THREE]]
  for (let n = 0; n < layers; n++) out.push(layer(out[n], replace))
  return out
}
/** The largest distance between two of the pieces. */
export const spread = (all: readonly Vec[]): number => Math.max(...all.flatMap((a) => all.map((b) => apart(a, b))))

// ------------------------------------------------------------------ length, and the library

export const LENGTH_MAX = 30
export const pairs = (n: number): number => (n * (n + 1)) / 2

export const LINES_MAX = 8
/** The share of «cheese» after «the Moon is made of» in a library that only counts its lines. */
export const cheeseShare = (tales: number, books: number): number => tales / (tales + books)

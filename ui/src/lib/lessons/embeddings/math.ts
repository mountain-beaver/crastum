// The invented maps of the lesson and how two words are compared on them. Pure.
import { add, dot, norm, sub, type Vec } from '../vectors/plane'

/** The cosine of the angle between two arrows from the origin; null when one has no direction. */
export function cosine(a: Vec, b: Vec): number | null {
  const lengths = norm(a) * norm(b)
  return lengths ? dot(a, b) / lengths : null
}

export const distance = (a: Vec, b: Vec): number => norm(sub(a, b))

// ------------------------------------------------------------------ the map of counts

/** The window of every map: so far right and so far up. */
export const WIDE = 10
export const HIGH = 9

/** How often each word stands near "feed" and near "repair" (invented counts). */
export const COUNTS = {
  cat: [8, 2],
  dog: [9, 1],
  bus: [1, 7],
  tram: [2, 8],
  moped: [0.5, 2],
  hamster: [7, 1],
  keyboard: [1, 7],
} as const satisfies Record<string, Vec>

/** Where the four sentences of the text put the word nobody has seen. */
export const GLIM: Vec = [3, 1]

/** The word "mouse" read from tales and from computer magazines, in any mix (0 to 1). */
export const mouse = (computer: number): Vec => [7 - 6 * computer, 1 + 6 * computer]

// ------------------------------------------------------------------ the learned map

export type Place = 'cat' | 'kitten' | 'dog' | 'puppy' | 'horse' | 'foal' | 'sheep' | 'lamb' | 'wool'

/** Invented places; the two axes have no meaning of their own. */
export const PLACES: Readonly<Record<Place, Vec>> = {
  cat: [1.5, 1.5],
  kitten: [3, 3.5],
  dog: [4, 1],
  puppy: [5.6, 2.9],
  horse: [7.5, 3.5],
  foal: [9.2, 5.6],
  sheep: [2.5, 5.5],
  lamb: [6.3, 7.3],
  wool: [3.8, 7.6],
}

/** The step from a grown animal to its young, taken from the cat. */
export const STEP: Vec = sub(PLACES.kitten, PLACES.cat)

/** Where the same step ends when it starts at another word. */
export const landing = (from: Place): Vec => add(PLACES[from], STEP)

/** The nearest word to a point; the words the question is made of are left out. */
export function nearest(point: Vec, without: readonly Place[] = []): Place {
  const rest = (Object.keys(PLACES) as Place[]).filter((w) => !without.includes(w))
  return rest.reduce((best, w) => (distance(PLACES[w], point) < distance(PLACES[best], point) ? w : best))
}

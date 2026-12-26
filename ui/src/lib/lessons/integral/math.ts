// The speeds of the lesson and the areas under them. Pure.

/** The opening: two runners for ten seconds. */
export const RACE = 10
export const anna = () => 4
export const boris = (t: number) => 1 + 0.5 * t
export const annaAt = (t: number) => 4 * t
export const borisAt = (t: number) => t + (t * t) / 4
/** Where their speeds are equal. */
export const EQUAL = 6
/** What Anna gains on Boris before that moment, and what he wins back after it, m. */
export const ANNA_GAINS = annaAt(EQUAL) - borisAt(EQUAL)
export const BORIS_GAINS = borisAt(RACE) - borisAt(EQUAL) - (annaAt(RACE) - annaAt(EQUAL))

/** A speed that keeps rising, from 2 to 7 m/s over six seconds. */
export const SPAN = 6
export const rise = (t: number) => {
  const u = t / SPAN
  return 2 + 5 * u * u * (3 - 2 * u)
}
export const RISE_DISTANCE = 27

/** The sums of `n` strips that take the speed at the start and at the end of their pieces. */
export function sums(n: number) {
  const dt = SPAN / n
  let lower = 0
  for (let i = 0; i < n; i++) lower += rise(i * dt) * dt
  const gap = (rise(SPAN) - rise(0)) * dt
  return { dt, lower, upper: lower + gap, gap }
}

/** The gap the learner is asked to reach, and the fewest strips that reach it. */
export const GAP = 2
export const FEWEST = Math.ceil(((rise(SPAN) - rise(0)) * SPAN) / GAP - 1e-9)

/** A walk forwards and back: the speed, the distance from the start and all the metres walked. */
export const walk = (t: number) => 4 - 2 * t
export const TURN = 2
export const place = (t: number) => 4 * t - t * t
export const walked = (t: number) => (t <= TURN ? place(t) : place(TURN) + (t - TURN) ** 2)
/** Where the learner is asked to stop, m from the start. */
export const BEHIND = -5
/** How fast the distance curve is asked to fall, m/s. */
export const FALL = -4

/** A height with a known function whose derivative it is. */
export const square = (t: number) => 3 * t * t
export const cube = (t: number) => t * t * t
export const FROM = 1
export const AREA_ASKED = 26

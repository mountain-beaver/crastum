// The chains of the lesson and their factors. Pure.

/** The square of the opening: its side grows with time. */
export const SIDE = 5
export const GROWTH = 2
export const sideAt = (t: number) => SIDE + GROWTH * t
export const areaAt = (t: number) => sideAt(t) ** 2
/** The stretch of time the opening looks at, s. */
export const TICK = 0.25
/** How fast the area grows at the start: the factor of the area times the factor of the side. */
export const AREA_RATE = 2 * SIDE * GROWTH

/** The factors a link of the first chain can have. */
export const FACTORS = [0.5, 1, 2, 3] as const
/** The factors of a link of the longer chain. */
export const LINKS = [-2, 0.5, 1.5, 2, 3] as const
export const LONG_GOAL = -3

/** y = u², u = 3x + 1. */
export const INNER = 3
export const inner = (x: number) => INNER * x + 1
export const outer = (u: number) => u * u
export const outerFactor = (u: number) => 2 * u
/** The step of x in the curved chain. */
export const SMALL = 0.1
/** Where the whole chain moves y 24 times as far as x. */
export const PLACE_GOAL = 24

export const LAYERS = 10
/** What has to arrive after all the layers: about a tenth of the step, and about ten of it. */
export const ARRIVALS: readonly (readonly [number, number])[] = [[0.085, 0.115], [8.5, 11.5]]
/** How long the step is after `layers` links of factor `w`, when it went in with length 1. */
export const after = (w: number, layers = LAYERS) => w ** layers

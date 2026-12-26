// The situations of the lesson on arrows: a river to cross, a step to repeat, a flag to reach and
// two arrows to compare. Pure; the numbers of the tasks are checked apart (checks.ts).
import type { Vec } from './plane'

/** The opening: a river 20 m wide, the engine straight across, the water sideways. */
export const RIVER = 20
export const ENGINE: Vec = [0, 4]
export const WATER: Vec = [3, 0]
export const CROSSING = RIVER / ENGINE[1]

/** A stronger engine, to be pointed by hand: its length stays the same. */
export const POWER = 5
export const heading = (x: number): Vec => [x, Math.sqrt(Math.max(0, POWER * POWER - x * x))]

/** The step to be drawn again, and where the second drawing of it begins. */
export const GIVEN: Vec = [3, 2]
export const ELSEWHERE: Vec = [-4, -1]

/** Stretch and add: from the end of `BASE` some number of `STEP` leads to the flag. */
export const STEP: Vec = [2, 2]
export const BASE: Vec = [4, -1]
export const FLAG: Vec = [1, -4]

/** The arrow others are measured along. */
export const ALONG: Vec = [4, 2]

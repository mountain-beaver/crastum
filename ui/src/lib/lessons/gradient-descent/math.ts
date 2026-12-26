// The landscapes of the lesson and the one rule: new place = old place - step size * slope.
// Pure; the numbers of the tasks are checked apart (checks.ts).
import type { Graph } from '../kit/motion.svelte'

export interface Loss extends Graph {
  slope: (w: number) => number
}

/** Two valleys with a hill between them; the left one is deeper. */
export const VALLEYS: Loss = {
  f: (w) => 0.09 * (w * w - 4) ** 2 + 0.3 * w + 0.95,
  slope: (w) => 0.36 * w * (w * w - 4) + 0.3,
  x: [-3.3, 3.3],
  y: [-0.5, 4.6],
}

/** One valley, for the rule itself. */
export const VALLEY: Loss = {
  f: (w) => 0.4 * (w - 1) ** 2 + 0.6,
  slope: (w) => 0.8 * (w - 1),
  x: [-3.3, 3.3],
  y: [-1, 8.6],
}

/** Loss w², slope 2w: here a step size above 1 throws the knob out. */
export const BOWL: Loss = {
  f: (w) => w * w,
  slope: (w) => 2 * w,
  x: [-3.6, 3.6],
  y: [-1.4, 12],
}

/** Every place the knob visits. Ends when it stands still, has left the picture, or after `most` steps. */
export function descend(loss: Loss, start: number, eta: number, most = 40): number[] {
  const path = [start]
  let w = start
  for (let i = 0; i < most; i++) {
    const next = w - eta * loss.slope(w)
    if (Math.abs(next - w) < 0.004) break
    path.push(next)
    w = next
    if (Math.abs(w) > 6) break
  }
  return path
}

// ------------------------------------------------------------------ two knobs

/** A ravine: steep across (b), gentle along (a). */
export const STEEP = 8
export const ravine = (a: number, b: number) => (a * a + STEEP * b * b) / 2
export const ravineSlope = (a: number, b: number): [number, number] => [a, STEEP * b]
export const MAP_X = [-4.4, 4.4] as const
export const MAP_Y = [-3, 3] as const

export function descendMap(a: number, b: number, eta: number, most = 60): [number, number][] {
  const path: [number, number][] = [[a, b]]
  for (let i = 0; i < most; i++) {
    const [sa, sb] = ravineSlope(a, b)
    const da = eta * sa
    const db = eta * sb
    if (Math.hypot(da, db) < 0.012) break
    a -= da
    b -= db
    path.push([a, b])
    if (Math.hypot(a, b) > 9) break
  }
  return path
}

/** The path never changes its direction by more than a few degrees. */
export function isStraight(path: readonly (readonly [number, number])[]): boolean {
  const start = path[0]
  const length = Math.hypot(...start)
  return path.length > 2 && path.every(([a, b]) => Math.abs(a * start[1] - b * start[0]) / length < 0.05 && a * start[0] + b * start[1] >= 0)
}

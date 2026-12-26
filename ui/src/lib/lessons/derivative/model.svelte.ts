// State of the derivative model: a guessed line, a second point that comes closer, a magnifier,
// a point that draws the slope of a curve, and a corner.
import { num } from '../kit/format'
import { Glide, Morph } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { AT, CORNER, secant, SPEED, TRAIN, WAVE, waveSlope } from './math'

export type Section = 'secant' | 'zoom' | 'trace' | 'corner'
export type Reply = 'close' | 'steep' | 'flat'
type Scene = Section | typeof START

const GRAPH = { [START]: TRAIN, secant: TRAIN, zoom: TRAIN, trace: WAVE, corner: CORNER } as const
const FIRST_LEAN = 1
export const LEAN_MAX = 9
export const H_MIN = 0.02
export const H_MAX = 2.1
export const X_MAX = 2.2
export const ZOOM_MAX = 100
const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, v))
const round = (v: number, step: number) => Number((Math.round(v / step) * step).toFixed(6))

export class SlopeModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  /** Slope of the line the learner turns by feel. */
  readonly lean = new Glide(FIRST_LEAN)
  /** The committed guess; null before it. */
  guessed: number | null = $state(null)
  h = $state(1.7)
  /** Where the point that draws the slope is, and how much it has drawn. */
  x = $state(-2)
  drawn: readonly [number, number] = $state.raw([-2, -2])
  /** Second point at the corner, and the slopes met on both sides. */
  c = $state(1.6)
  seen: { left: boolean; right: boolean } = $state.raw({ left: false, right: true })
  /** Enlargement as a power: 0 is 1 time, 1 is 100 times. */
  readonly power = new Glide(0)
  done = $state(false)
  touched = $state(false)
  readonly graph = new Morph(TRAIN)

  readonly times = $derived(ZOOM_MAX ** this.power.value)
  readonly slope = $derived.by(() => {
    switch (this.scene) {
      case START:
        return this.lean.value
      case 'secant':
        return secant(TRAIN.f, AT, this.h)
      case 'zoom':
        return SPEED
      case 'trace':
        return waveSlope(this.x)
      case 'corner':
        return secant(CORNER.f, 0, this.c)
    }
  })

  show(scene: string) {
    if (scene === this.scene || !Object.hasOwn(GRAPH, scene)) return
    this.scene = scene as Scene
    this.touched = false
    this.done = false
    this.h = 1.7
    this.x = -2
    this.drawn = [-2, -2]
    this.c = 1.6
    this.seen = { left: false, right: true }
    this.power.to(0)
    this.graph.to(GRAPH[this.scene])
    if (scene === START) this.lean.to(this.guessed === null ? FIRST_LEAN : SPEED)
  }

  guess() {
    const value = this.lean.value
    this.guessed = value
    this.lean.to(SPEED, 900)
    const reply: Reply = Math.abs(value - SPEED) <= 0.35 ? 'close' : value > SPEED ? 'steep' : 'flat'
    return { reply, values: { value: num(value, 1) } }
  }

  /** Turns the line towards a place on the plot. */
  aim(x: number, y: number) {
    this.touched = true
    if (x > AT + 0.02) this.turn((y - TRAIN.f(AT)) / (x - AT))
    else if (y > TRAIN.f(AT)) this.turn(LEAN_MAX)
  }

  turn(lean: number) {
    this.touched = true
    this.lean.set(clamp(lean, 0, LEAN_MAX))
  }

  /** Brings the second point to a distance h; close enough counts. */
  bring(h: number) {
    this.touched = true
    this.h = clamp(h, H_MIN, H_MAX)
    if (this.slope < SPEED + 0.1) this.done = true
  }

  nudge(by: number) {
    // Finer near the end, where the slope still changes in the second digit.
    const step = this.h > 0.2001 || (by > 0 && this.h >= 0.2) ? 0.1 : 0.02
    this.bring(round(this.h + by * step, step))
  }

  magnify(power: number) {
    this.touched = true
    this.power.set(clamp(power, 0, 1))
    if (this.scene === 'zoom' && this.times >= 40) this.done = true
  }

  trace(x: number) {
    this.touched = true
    this.x = clamp(x, -X_MAX, X_MAX)
    // The flat places catch a finger that is close.
    for (const flat of [-1, 1]) if (Math.abs(this.x - flat) < 0.035) this.x = flat
    this.drawn = [Math.min(this.drawn[0], this.x), Math.max(this.drawn[1], this.x)]
    if (Math.abs(waveSlope(this.x)) < 0.04) this.done = true
  }

  cross(x: number) {
    this.touched = true
    // The two points never meet: at 0 there is no line through them.
    const side = Math.abs(x) < 0.08 ? (x < 0 || (x === 0 && this.c > 0) ? -0.08 : 0.08) : x
    this.c = clamp(side, -2.2, 2.2)
    this.seen = { left: this.seen.left || this.c < 0, right: this.seen.right || this.c > 0 }
    if (this.seen.left && this.seen.right) this.done = true
  }

  stop() {
    this.lean.stop()
    this.power.stop()
    this.graph.stop()
  }
}

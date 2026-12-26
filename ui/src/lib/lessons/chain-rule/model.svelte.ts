// State of the chain rule model: the growing square, a chain with two factors to set, a place to
// move along a curved chain, a longer chain, and ten equal layers.
import { Glide } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { after, ARRIVALS, FACTORS, inner, INNER, LINKS, LONG_GOAL, outer, outerFactor, PLACE_GOAL, SMALL, TICK } from './math'

export type Section = 'rates' | 'place' | 'longer' | 'layers'
export type Reply = 'four' | 'ten' | 'twenty'
type Scene = Section | typeof START

const SCENES: readonly string[] = [START, 'rates', 'place', 'longer', 'layers']
export const DX_MIN = 0.1
export const DX_MAX = 0.4
export const X_MAX = 2
export const W_MIN = 0.5
export const W_MAX = 1.5
const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, v))
const snap = (v: number, step: number) => Number((Math.round(v / step) * step).toFixed(6))

export class ChainModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  guessed = $state(false)
  /** Seconds of growth of the square shown so far. */
  readonly time = new Glide(0)
  /** The step of x and the factors of the two links, in the first chain. */
  dx = $state(0.3)
  a = $state(3)
  b = $state(2)
  /** Where x stands in the curved chain. */
  x = $state(0.2)
  links: readonly number[] = $state.raw([2, 1.5, 1.5])
  /** Factor of every layer. */
  w = $state(1)
  /** Which of the two arrivals have been found. */
  found: readonly boolean[] = $state.raw([false, false])
  done = $state(false)
  touched = $state(false)

  /** How far y goes for one unit of x in the first chain. */
  readonly rate = $derived(this.a * this.b)
  readonly u = $derived(inner(this.x))
  readonly du = INNER * SMALL
  readonly dy = $derived(outer(this.u + this.du) - outer(this.u))
  readonly outerFactor = $derived(outerFactor(this.u))
  readonly total = $derived(this.links.reduce((p, f) => p * f, 1))
  readonly arrives = $derived(after(this.w))

  show(scene: string) {
    if (scene === this.scene || !SCENES.includes(scene)) return
    this.scene = scene as Scene
    this.time.stop()
    this.time.set(this.guessed ? TICK : 0)
    this.dx = 0.3
    this.a = 3
    this.b = 2
    this.x = 0.2
    this.links = [2, 1.5, 1.5]
    this.w = 1
    this.found = [false, false]
    this.done = false
    this.touched = false
  }

  guess(option: Reply = 'ten') {
    this.guessed = true
    this.time.to(TICK, 1600)
    return { reply: option }
  }

  step(dx: number) {
    this.touched = true
    this.dx = clamp(snap(dx, 0.05), DX_MIN, DX_MAX)
  }

  /** Sets one of the two factors of the first chain by its place in the list. */
  factor(link: 'a' | 'b', index: number) {
    this.touched = true
    this[link] = FACTORS[clamp(Math.round(index), 0, FACTORS.length - 1)]
    // Undoing each other is the point: a link at 1 does nothing by itself.
    if (this.a !== 1 && this.rate === 1) this.done = true
  }

  move(x: number) {
    this.touched = true
    this.x = clamp(snap(x, 0.1), 0, X_MAX)
  }

  /** Let go of the slider: only here the place and the factor count, not on the way. */
  settle() {
    if (this.scene === 'place' && Math.abs(INNER * this.outerFactor - PLACE_GOAL) < 1e-9) this.done = true
    if (this.scene !== 'layers') return
    this.found = this.found.map((was, i) => was || (this.arrives >= ARRIVALS[i][0] && this.arrives <= ARRIVALS[i][1]))
    if (this.found.every(Boolean)) this.done = true
  }

  /** The next factor for one link of the longer chain. */
  cycle(link: number) {
    this.touched = true
    this.links = this.links.map((f, i) => (i === link ? LINKS[(LINKS.indexOf(f as (typeof LINKS)[number]) + 1) % LINKS.length] : f))
    if (Math.abs(this.total - LONG_GOAL) < 1e-9) this.done = true
  }

  weigh(w: number) {
    this.touched = true
    this.w = clamp(snap(w, 0.01), W_MIN, W_MAX)
  }

  stop() {
    this.time.stop()
  }
}

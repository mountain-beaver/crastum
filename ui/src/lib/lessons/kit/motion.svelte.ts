// Movement of a model. Everything lands at once under `prefers-reduced-motion` (and in unit tests):
// the end state always tells the same as the way there.
import { prefersReducedMotion } from '../../ui/motion'
import type { Span } from './view'

const still = () => typeof requestAnimationFrame !== 'function' || prefersReducedMotion()
const ease = (u: number) => 1 - (1 - u) ** 3
export const mix = (a: number, b: number, u: number) => a + (b - a) * u

/** Time of a change between two states of a model, ms. */
export const CHANGE_MS = 620

/** A number that glides to its next value. */
export class Glide {
  #value = $state(0)
  #frame = 0

  constructor(value: number) {
    this.#value = value
  }

  get value(): number {
    return this.#value
  }

  set(value: number) {
    this.stop()
    this.#value = value
  }

  to(value: number, ms = CHANGE_MS) {
    this.stop()
    if (still() || value === this.#value) {
      this.#value = value
      return
    }
    const from = this.#value
    let start = 0
    const tick = (now: number) => {
      start ||= now
      const u = Math.min(1, (now - start) / ms)
      this.#value = mix(from, value, ease(u))
      if (u < 1) this.#frame = requestAnimationFrame(tick)
    }
    this.#frame = requestAnimationFrame(tick)
  }

  stop() {
    if (typeof cancelAnimationFrame === 'function') cancelAnimationFrame(this.#frame)
  }
}

/** Plays a list of steps: `at` runs from 0 to the number of steps. */
export class Play {
  at = $state(0)
  running = $state(false)
  #frame = 0

  /** `pace` is the time of step i, ms. */
  start(steps: number, pace: (i: number) => number, from = 0) {
    this.stop()
    if (still() || steps <= from) {
      this.at = steps
      return
    }
    this.at = from
    this.running = true
    let last = 0
    const tick = (now: number) => {
      const passed = last ? Math.min(64, now - last) : 0
      last = now
      this.at = Math.min(steps, this.at + passed / pace(Math.floor(this.at)))
      if (this.at < steps) this.#frame = requestAnimationFrame(tick)
      else this.running = false
    }
    this.#frame = requestAnimationFrame(tick)
  }

  stop() {
    if (typeof cancelAnimationFrame === 'function') cancelAnimationFrame(this.#frame)
    this.running = false
  }
}

/** A curve and the window it is seen through. */
export interface Graph {
  f: (x: number) => number
  x: Span
  y: Span
}

/** One curve that turns into the next, together with its window. */
export class Morph {
  #from: Graph = $state.raw({ f: () => 0, x: [0, 1], y: [0, 1] })
  #to: Graph = $state.raw({ f: () => 0, x: [0, 1], y: [0, 1] })
  #u = new Glide(1)

  constructor(graph: Graph) {
    this.#from = graph
    this.#to = graph
  }

  get target(): Graph {
    return this.#to
  }

  get x(): Span {
    return this.#between(this.#from.x, this.#to.x)
  }

  get y(): Span {
    return this.#between(this.#from.y, this.#to.y)
  }

  #between(a: Span, b: Span): Span {
    const u = this.#u.value
    return [mix(a[0], b[0], u), mix(a[1], b[1], u)]
  }

  f = (x: number): number => {
    const u = this.#u.value
    return u >= 1 ? this.#to.f(x) : mix(this.#from.f(x), this.#to.f(x), u)
  }

  to(graph: Graph) {
    if (graph === this.#to) return
    const { x, y } = this
    const u = this.#u.value
    const { f: a } = this.#from
    const { f: b } = this.#to
    this.#from = u >= 1 ? this.#to : { f: (v) => mix(a(v), b(v), u), x, y }
    this.#to = graph
    this.#u.set(0)
    this.#u.to(1)
  }

  stop() {
    this.#u.stop()
  }
}

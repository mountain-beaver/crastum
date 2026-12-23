// The Ferris wheel's model over LessonThread: one angle for the wheel, the tasks and the
// request, and every number read from the topic's scene tables. Motion mirrors the Studio's
// conversation: gliding frames, a pause at the top for the `top` lens, whole degrees only.
import { content } from '../../../lib/bridge/content'
import type { SceneLens } from '../../../lib/bridge/chat'
import { prefersReducedMotion } from '../../../lib/ui/motion'
import type { LessonThread } from '../state.svelte'

interface Fact {
  x: number
  y: number
}

export interface StageMark {
  role: 'start' | 'target' | 'mark'
  angle: number
  x: number
  y: number
}

/** What Stage.svelte reads from its model: the Studio's Talk or the lesson's Wheel. */
export interface StageModel {
  readonly live: { at: number; spec: { lens: SceneLens | null; start: number | null; target: number | null } } | null
  readonly board: { point?: readonly [number, number] } | null
  readonly marks: readonly StageMark[]
  readonly playing: boolean
  facts(angle: number): { x: number; y: number }
  move(value: number, settle?: boolean): void
  stop(): void
  replay(): void
  turn(): void
  travel(degrees: number): void
}

const isDeg = (v: number) => Number.isInteger(v) && v >= 0 && v <= 360

function fact(angle: number): Fact {
  const state = content.sceneState('sine', angle)
  // The table row of the angle holds [cos, sin] in the topic's column order.
  const row = state.rows.find((r) => r.current) ?? state.rows.find((r) => r.input === angle)
  return { x: row?.values[0] ?? 0, y: row?.values[1] ?? 0 }
}

export class Wheel implements StageModel {
  #raf = 0
  #timer: ReturnType<typeof setTimeout> | undefined
  #facts = new Map<number, Fact>()
  #dead = false
  playing = $state(false)

  constructor(readonly thread: LessonThread) {}

  get live() {
    const p = this.thread.picture
    return {
      at: Math.min(360, Math.max(0, Math.round(this.thread.value))),
      spec: { lens: p.lens, start: p.start, target: p.target },
    }
  }

  get board() {
    const f = this.facts(this.thread.value)
    return { point: [f.x, f.y] as [number, number] }
  }

  /** The picture's marked states, each drawn where the core puts it. */
  get marks(): StageMark[] {
    const p = this.thread.picture
    const out: StageMark[] = []
    const add = (role: StageMark['role'], angle: number | null) => {
      if (angle === null || out.some((m) => m.angle === angle)) return
      out.push({ role, angle, ...this.facts(angle) })
    }
    add('start', p.start)
    for (const a of p.marks) add('mark', a)
    add('target', p.target)
    return out
  }

  facts = (angle: number): Fact => {
    const have = this.#facts.get(angle)
    if (have) return have
    const f = fact(angle)
    if (Number.isFinite(f.x) && Number.isFinite(f.y)) this.#facts.set(angle, f)
    return f
  }

  #set(value: number) {
    const at = Math.min(360, Math.max(0, Math.round(value)))
    if (this.thread.value === at) return
    this.thread.value = at
  }

  move(value: number, _settle = true) {
    if (!Number.isFinite(value)) return
    this.stop()
    this.#set(value)
  }

  stop() {
    cancelAnimationFrame(this.#raf)
    this.#raf = 0
    if (this.#timer !== undefined) {
      clearTimeout(this.#timer)
      this.#timer = undefined
    }
    if (this.playing) this.playing = false
    this.#set(this.thread.value)
  }

  /** Travels through the states between, so the motion is the model's own. */
  #glide(to: number, ms: number | null, done: () => void) {
    const from = this.thread.value
    if (prefersReducedMotion() || from === to) {
      this.#set(to)
      done()
      return
    }
    const start = performance.now()
    const span = ms ?? Math.min(1400, 280 + Math.abs(to - from) * 5)
    const tick = (now: number) => {
      if (this.#dead) return
      const k = Math.min(1, (now - start) / span)
      const eased = ms === null ? (k < 0.5 ? 2 * k * k : 1 - (-2 * k + 2) ** 2 / 2) : k
      this.#set(from + (to - from) * eased)
      if (k < 1) this.#raf = requestAnimationFrame(tick)
      else done()
    }
    this.#raf = requestAnimationFrame(tick)
  }

  /** Runs the point through `stops` in order, resting a moment at each but the last. */
  #run(stops: number[], ms: number | null = null) {
    this.stop()
    if (this.#dead) return
    this.playing = true
    const rest = prefersReducedMotion() ? 700 : 550
    const step = (i: number) => {
      if (this.#dead || !this.playing) return
      if (i >= stops.length) {
        this.playing = false
        return
      }
      this.#glide(stops[i], ms, () => {
        if (this.#dead || !this.playing) return
        if (i === stops.length - 1) step(i + 1)
        else this.#timer = setTimeout(() => step(i + 1), rest)
      })
    }
    step(0)
  }

  replay() {
    const p = this.thread.picture
    if (p.lens === 'wave' && (p.start === null || p.target === null)) return this.turn()
    const end = p.target ?? p.marks.at(-1) ?? null
    if (p.start === null || end === null) return
    this.stop()
    this.#set(p.start)
    const pause = p.lens === 'top' ? 90 : null
    this.playing = true
    this.#timer = setTimeout(
      () => {
        this.#timer = undefined
        this.#run(pause !== null ? [pause, end] : [end])
      },
      prefersReducedMotion() ? 700 : 350,
    )
  }

  /** One full turn from the start, so the wave is drawn from its beginning. */
  turn() {
    if (this.playing) return this.stop()
    this.#set(0)
    if (prefersReducedMotion()) this.#run([90, 180, 270, 360])
    else this.#run([360], 5200)
  }

  travel(degrees: number) {
    if (!isDeg(degrees)) return
    this.#run([degrees])
  }

  destroy() {
    this.#dead = true
    this.stop()
  }
}

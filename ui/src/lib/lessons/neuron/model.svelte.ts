// State of the neuron model: the inputs being tried, the knobs of one neuron, the second layer and
// the two lines of the small network, scene by scene.
import { Play } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { answer, CLOUD, collapse, CROSS, FIRST, layered, onSide, PART_A, PART_B, slanted, sumOf, total, type Neuron, type Vec } from './math'

export type Section = 'sum' | 'turn' | 'bend' | 'three'
export type Reply = 'yes' | 'no' | 'big'
type Scene = Section | typeof START

const SCENES: readonly string[] = [START, 'sum', 'turn', 'bend', 'three']
/** Frames of the line that sweeps the four points after the guess. */
export const SWEEP = 6
export const ZEROS_WANTED = 3
/** The limits of the dials, by scene. */
export const LIMITS = {
  turn: { w: 3, b: 4 },
  bend: { w: 2, b: 2 },
  three: { w: 2, b: 1.5 },
} as const
export const PROBE_MAX = 3
export const LINE_MAX = 4

const BEGIN = {
  probe: [2, 1] as Vec,
  knobs: [1, -1, 0] as Neuron,
  mix: [1, -1, 0] as Neuron,
  lines: [1, 3] as const,
  third: [1, 1, -0.5] as Neuron,
}

const clamp = (v: number, max: number) => Math.max(-max, Math.min(max, v))
/** To halves, without -0. */
const half = (v: number) => Math.round(v * 2) / 2 || 0
const replaced = (n: Neuron, i: number, v: number): Neuron => [i === 0 ? v : n[0], i === 1 ? v : n[1], i === 2 ? v : n[2]]

export class NeuronModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  done = $state(false)
  touched = $state(false)
  guessed = $state(false)
  /** The pair of inputs the learner tries. */
  probe: Vec = $state.raw(BEGIN.probe)
  /** Inputs found with a sum of exactly zero. */
  zeros: readonly Vec[] = $state.raw([])
  knobs: Neuron = $state.raw(BEGIN.knobs)
  /** The third neuron while it takes the plain sums. */
  mix: Neuron = $state.raw(BEGIN.mix)
  bent = $state(false)
  /** The two lines of the small network: x1 + x2 = lines[i]. */
  lines: readonly [number, number] = $state.raw(BEGIN.lines)
  third: Neuron = $state.raw(BEGIN.third)
  readonly play = new Play()

  readonly sum = $derived(sumOf(FIRST, this.probe))

  /** The line that goes round after the guess. It can never have all four points right. */
  readonly sweeping = $derived.by((): Neuron => {
    const angle = ((45 + (this.play.at / SWEEP) * 270) * Math.PI) / 180
    return [Math.cos(angle), Math.sin(angle), -1.2]
  })

  readonly right = $derived.by(() => {
    if (this.scene === 'turn') return onSide(CLOUD, (p) => answer(this.knobs, p))
    if (this.scene === 'three') return onSide(CROSS, layered(slanted(this.lines[0]), slanted(this.lines[1]), this.third))
    return onSide(CROSS, (p) => answer(this.sweeping, p))
  })

  /** What the two layers without a bend amount to. */
  readonly one = $derived(collapse(PART_A, PART_B, this.mix))

  show(scene: string) {
    if (scene === this.scene || !SCENES.includes(scene)) return
    this.scene = scene as Scene
    if (scene !== START) this.play.stop()
    else if (this.guessed) this.play.at = SWEEP
    this.done = false
    this.touched = false
    this.probe = BEGIN.probe
    this.zeros = []
    this.knobs = BEGIN.knobs
    this.mix = BEGIN.mix
    this.bent = false
    this.lines = BEGIN.lines
    this.third = BEGIN.third
  }

  guess(option: Reply = 'no') {
    this.guessed = true
    this.play.start(SWEEP, () => 480)
    return { reply: option }
  }

  // ---------------------------------------------------------------- one neuron

  moveProbe(x: number, y: number) {
    const next: Vec = [half(clamp(x, PROBE_MAX)), half(clamp(y, PROBE_MAX))]
    if (next[0] === this.probe[0] && next[1] === this.probe[1]) return
    this.probe = next
    this.touched = true
    if (sumOf(FIRST, next) !== 0 || this.zeros.some(([a, b]) => a === next[0] && b === next[1])) return
    this.zeros = [...this.zeros, next]
    if (this.zeros.length >= ZEROS_WANTED) this.done = true
  }

  nudgeProbe(dx: number, dy: number) {
    this.moveProbe(this.probe[0] + dx * 0.5, this.probe[1] + dy * 0.5)
  }

  setKnob(i: 0 | 1 | 2, value: number) {
    this.knobs = replaced(this.knobs, i, value)
    this.touched = true
    if (onSide(CLOUD, (p) => answer(this.knobs, p)) === total(CLOUD)) this.done = true
  }

  // ---------------------------------------------------------------- layers

  setMix(i: 0 | 1 | 2, value: number) {
    this.mix = replaced(this.mix, i, value)
    this.touched = true
  }

  setBent(bent: boolean) {
    this.bent = bent
    this.touched = true
    this.rest()
  }

  /**
   * The learner let go of a weight: passing through the right value does not count. Does the whole
   * network, without the bend, answer 1 exactly to the right of the vertical axis?
   */
  rest() {
    const [w1, w2, b] = this.one
    if (this.scene === 'bend' && !this.bent && w1 > 0 && w2 === 0 && b === 0) this.done = true
  }

  moveLine(i: 0 | 1, t: number) {
    const value = half(clamp(t, LINE_MAX))
    if (value === this.lines[i]) return
    this.lines = i === 0 ? [value, this.lines[1]] : [this.lines[0], value]
    this.touched = true
    this.#solve()
  }

  setThird(i: 0 | 1 | 2, value: number) {
    this.third = replaced(this.third, i, value)
    this.touched = true
    this.#solve()
  }

  #solve() {
    if (onSide(CROSS, layered(slanted(this.lines[0]), slanted(this.lines[1]), this.third)) === total(CROSS)) this.done = true
  }

  stop() {
    this.play.stop()
  }
}

// State of the functions model: an input led along the axis, a changed rule, a circle that is cut
// until it is a function, and the steps that undo a machine.
import { Glide } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { PAIR, SOUGHT, hill, TARGET, undoes, type Step } from './math'

export type Section = 'record' | 'shift' | 'single' | 'undo'
export type Reply = 'left' | 'right' | 'down'
type Scene = Section | typeof START

export const X_MAX = 3
export const PROBE_MAX = 3
/** How much the dials of the changed rule can add. */
export const ADD_MAX = 3
export const AT_MAX = 3.3
export const CUT_MIN = -3
export const CUT_MAX = 2.5
export const INPUT_MIN = -2
export const INPUT_MAX = 3
const SCENES: readonly string[] = [START, 'record', 'shift', 'single', 'undo']
const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, v))
const tenth = (v: number) => Math.round(v * 10) / 10

export class FunctionModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  /** 0: the hill as it was; 1: the machine subtracts 2 first. */
  readonly moved = new Glide(0)
  guessed = $state(false)
  x = $state(-2.4)
  /** The part of the axis already fed to the machine. */
  seen: readonly [number, number] = $state.raw([-2.4, -2.4])
  found: readonly number[] = $state.raw([])
  inner = $state(-2)
  outer = $state(0)
  probe = $state(3)
  at = $state(1.5)
  cut = $state(CUT_MIN)
  input = $state(1)
  chain: readonly Step[] = $state.raw([])
  done = $state(false)
  touched = $state(false)

  show(scene: string) {
    if (scene === this.scene || !SCENES.includes(scene)) return
    this.scene = scene as Scene
    this.done = false
    this.touched = false
    this.x = -2.4
    this.seen = [-2.4, -2.4]
    this.found = []
    this.inner = -2
    this.outer = 0
    this.probe = 3
    this.at = 1.5
    this.cut = CUT_MIN
    this.input = 1
    this.chain = []
    this.moved.set(this.guessed ? 1 : 0)
  }

  guess(option: Reply = 'right') {
    this.guessed = true
    this.moved.to(1, 1400)
    return { reply: option }
  }

  // ---------------------------------------------------------------- the record of answers

  feed(x: number) {
    this.touched = true
    this.x = tenth(clamp(x, -X_MAX, X_MAX))
    this.seen = [Math.min(this.seen[0], this.x), Math.max(this.seen[1], this.x)]
  }

  /** Let go on an input: the two that answer 3 are kept. */
  keep() {
    if (!(PAIR as readonly number[]).includes(this.x) || Math.abs(hill(this.x) - SOUGHT) > 1e-9 || this.found.includes(this.x)) return
    this.found = [...this.found, this.x]
    if (this.found.length === PAIR.length) this.done = true
  }

  // ---------------------------------------------------------------- inside and outside

  change(inner: number, outer: number) {
    this.touched = true
    this.inner = Math.round(clamp(inner, -ADD_MAX, ADD_MAX))
    this.outer = Math.round(clamp(outer, -ADD_MAX, ADD_MAX))
    if (this.inner === TARGET.inner && this.outer === TARGET.outer) this.done = true
  }

  try(x: number) {
    this.touched = true
    this.probe = tenth(clamp(x, -PROBE_MAX, PROBE_MAX))
  }

  // ---------------------------------------------------------------- one input, one answer

  look(x: number) {
    this.touched = true
    this.at = tenth(clamp(x, -AT_MAX, AT_MAX))
  }

  trim(cut: number) {
    this.touched = true
    const v = tenth(clamp(cut, CUT_MIN, CUT_MAX))
    // The middle catches a finger that is close.
    this.cut = Math.abs(v) < 0.25 ? 0 : v
  }

  /** Let go of the cut: a function with nothing lost that could have stayed. */
  settle() {
    if (this.cut === 0) this.done = true
  }

  // ---------------------------------------------------------------- undoing

  take(x: number) {
    this.touched = true
    this.input = Math.round(clamp(x, INPUT_MIN, INPUT_MAX) * 2) / 2
  }

  /** Adds a step to the way back; a third one starts a new way. */
  press(step: Step) {
    this.touched = true
    this.chain = this.chain.length >= 2 ? [step] : [...this.chain, step]
    if (this.chain.length === 2 && undoes(this.chain)) this.done = true
  }

  stop() {
    this.moved.stop()
  }
}

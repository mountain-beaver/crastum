// State of the word map: the point the learner holds in each scene and the texts it was read from.
import { Glide } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { clamp, same, snap, type Vec } from '../vectors/plane'
import { COUNTS, cosine, distance, GLIM, HIGH, landing, mouse, nearest, PLACES, WIDE } from './math'

export type Section = 'company' | 'angle' | 'steps' | 'texts'
export type Reply = 'letters' | 'neighbours' | 'nothing'
export type Source = 'horse' | 'sheep'
type Scene = Section | typeof START

const SCENES: readonly string[] = [START, 'company', 'angle', 'steps', 'texts']
/** Where the held point starts in each scene. */
const BEGIN: Readonly<Record<Section, Vec>> = { company: [6, 5], angle: [7, 4], steps: PLACES.horse, texts: [6, 5] }
/** How far one arrow key goes. */
export const STEP_COUNTS = 0.5
export const STEP_PLACES = 0.25
/** The goal of the angle: this far from the cat, and still this much like it. */
export const FAR = 5
export const ALIKE = 0.99
const NEAR_ENOUGH = 0.3

export class MapModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  done = $state(false)
  touched = $state(false)
  point: Vec = $state.raw(BEGIN.company)
  from: Source = $state('horse')
  /** The starting words from which the step has been followed to its end. */
  found: ReadonlySet<Source> = $state.raw(new Set<Source>())
  /** Share of computer magazines in the texts, 0 to 1. */
  computer = $state(0)
  guessed = $state(false)
  /** 0: the words wait in a column. 1: each stands where its counts put it. */
  readonly placed = new Glide(0)

  readonly toCat = $derived(cosine(this.point, COUNTS.cat))
  readonly fromCat = $derived(distance(this.point, COUNTS.cat))
  readonly mouse = $derived(mouse(this.computer))
  readonly toHamster = $derived(cosine(this.mouse, COUNTS.hamster) ?? 0)
  readonly toKeyboard = $derived(cosine(this.mouse, COUNTS.keyboard) ?? 0)
  /** The word the held point is closest to on the learned map. */
  readonly closest = $derived(nearest(this.point, ['cat', 'kitten', this.from]))

  show(scene: string) {
    if (scene === this.scene || !SCENES.includes(scene)) return
    this.scene = scene as Scene
    this.done = false
    this.touched = false
    this.point = scene === START ? BEGIN.company : BEGIN[scene as Section]
    this.from = 'horse'
    this.found = new Set()
    this.computer = 0
    this.placed.set(this.guessed ? 1 : 0)
  }

  guess(option: Reply = 'neighbours') {
    this.guessed = true
    this.placed.to(1, 1100)
    return { reply: option }
  }

  /** The held point goes to a place, on the grid of the scene and inside the map. */
  move(to: Vec) {
    const step = this.scene === 'steps' ? STEP_PLACES : STEP_COUNTS
    this.touched = true
    this.point = [clamp(snap(to[0], step), 0, WIDE), clamp(snap(to[1], step), 0, HIGH)]
    this.judge()
  }

  nudge(dx: number, dy: number) {
    const step = this.scene === 'steps' ? STEP_PLACES : STEP_COUNTS
    this.move([this.point[0] + dx * step, this.point[1] + dy * step])
  }

  startFrom(from: Source) {
    if (from === this.from) return
    this.from = from
    this.point = PLACES[from]
  }

  read(computer: number) {
    this.touched = true
    this.computer = clamp(snap(computer, 0.1), 0, 1)
  }

  /** Let go of the mix: passing over the middle does not count. */
  settle() {
    if (this.scene === 'texts' && this.computer === 0.5) this.done = true
  }

  private judge() {
    if (this.scene === 'company' && same(this.point, GLIM)) this.done = true
    if (this.scene === 'angle' && (this.toCat ?? 0) >= ALIKE && this.fromCat >= FAR) this.done = true
    if (this.scene === 'steps' && distance(this.point, landing(this.from)) <= NEAR_ENOUGH) {
      this.found = new Set([...this.found, this.from])
      if (this.found.size === 2) this.done = true
    }
  }

  stop() {
    this.placed.stop()
  }
}

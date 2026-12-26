// State of the chance model: two records to tell apart, a tack to throw, a lucky start that drowns,
// the table of two dice, the square of two events and rolls until a six is likely.
import { Play } from '../kit/motion.svelte'
import { START, type LessonModel } from '../types'
import { atLeastOnce, CELLS, leadShare, MOST, shareAfter, SIX, sumOf, TACK } from './math'

export type Section = 'share' | 'drown' | 'grid' | 'area' | 'atleast'
export type Reply = 'top' | 'bottom' | 'even'
type Scene = Section | typeof START

const SCENES: readonly string[] = [START, 'share', 'drown', 'grid', 'area', 'atleast']
/** Throws before the estimate is worth anything, and how near it has to be. */
export const ENOUGH = 300
export const NEAR = 0.04
export const LEAD_START = 10
export const TOSSES_MAX = 1000
export const LEAD_MAX = 100
export const LIKELY = 0.6
export const RARE = 0.4
export const ROLLS_MAX = 12
const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, v))
const hundredths = (v: number) => Math.round(v * 100) / 100

export class ChanceModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  done = $state(false)
  /** The opening guess is made: the records show which is which. */
  revealed = $state(false)
  /** Throws asked for; `play` shows them arriving. */
  asked = $state(0)
  readonly play = new Play()
  estimate = $state(0.5)
  /** What became of the last check of the estimate. */
  judged: 'no' | 'off' | 'yes' = $state('no')
  touched = $state(false)
  tosses = $state(LEAD_START)
  lead = $state(LEAD_START)
  marked: ReadonlySet<number> = $state.raw(new Set<number>())
  a = $state(0.5)
  b = $state(0.8)
  rolls = $state(1)
  verdict: 'none' | 'few' | 'many' | 'fewest' = $state('none')

  readonly shown = $derived(Math.min(this.asked, Math.floor(this.play.at + 1e-6)))
  readonly share = $derived(shareAfter(this.shown))
  readonly ready = $derived(this.asked >= ENOUGH)
  readonly full = $derived(this.asked >= MOST)
  readonly headShare = $derived(leadShare(this.tosses, this.lead))
  readonly both = $derived(this.a * this.b)
  readonly once = $derived(atLeastOnce(SIX, this.rolls))

  show(scene: string) {
    if (scene === this.scene || !SCENES.includes(scene)) return
    this.scene = scene as Scene
    this.done = false
    this.touched = false
    this.play.stop()
    this.play.at = 0
    this.asked = 0
    this.estimate = 0.5
    this.judged = 'no'
    this.tosses = LEAD_START
    this.lead = LEAD_START
    this.marked = new Set()
    this.a = 0.5
    this.b = 0.8
    this.rolls = 1
    this.verdict = 'none'
  }

  guess(option: Reply = 'even') {
    this.revealed = true
    return { reply: option }
  }

  // ---------------------------------------------------------------- the tack

  toss(times: number) {
    const before = this.shown
    const asked = Math.min(MOST, this.asked + times)
    if (asked === this.asked) return
    this.asked = asked
    this.judged = 'no'
    // Every batch takes about the same short time, however large it is.
    const pace = Math.max(1, Math.min(220, 900 / (asked - before)))
    this.play.start(asked, () => pace, before)
  }

  setEstimate(estimate: number) {
    this.touched = true
    this.judged = 'no'
    this.estimate = hundredths(clamp(estimate, 0.1, 1))
  }

  judge() {
    if (!this.ready) return
    const near = Math.abs(this.estimate - TACK) <= NEAR + 1e-9
    this.judged = near ? 'yes' : 'off'
    if (near) this.done = true
  }

  // ---------------------------------------------------------------- luck drowned

  setSeries(tosses: number, lead: number) {
    this.touched = true
    this.tosses = clamp(Math.round(tosses / 10) * 10, 10, TOSSES_MAX)
    // The lead cannot be larger than the series; both stay even, so heads and tails are whole.
    this.lead = clamp(Math.round(lead / 2) * 2, 0, Math.min(LEAD_MAX, this.tosses))
    if (this.scene === 'drown' && this.lead > LEAD_START && this.headShare <= 0.55 + 1e-9) this.done = true
  }

  // ---------------------------------------------------------------- two dice

  mark(cell: number) {
    const marked = new Set(this.marked)
    if (!marked.delete(cell)) marked.add(cell)
    this.marked = marked
    this.judgeGrid()
  }

  clearMarks() {
    this.marked = new Set()
  }

  private judgeGrid() {
    const sevens = CELLS.filter((c) => sumOf(c) === 7)
    if (this.marked.size === sevens.length && sevens.every((c) => this.marked.has(c))) this.done = true
  }

  // ---------------------------------------------------------------- two events

  setEvents(a: number, b: number) {
    this.touched = true
    this.a = hundredths(clamp(a, 0.1, 1))
    this.b = hundredths(clamp(b, 0.1, 1))
    if (this.scene === 'area' && this.a >= LIKELY && this.b >= LIKELY && this.both < RARE - 1e-9) this.done = true
  }

  // ---------------------------------------------------------------- at least one six

  setRolls(rolls: number) {
    this.verdict = 'none'
    this.rolls = clamp(Math.round(rolls), 1, ROLLS_MAX)
  }

  claimFewest() {
    if (this.once <= 0.5) this.verdict = 'few'
    else if (atLeastOnce(SIX, this.rolls - 1) > 0.5) this.verdict = 'many'
    else {
      this.verdict = 'fewest'
      this.done = true
    }
  }

  stop() {
    this.play.stop()
  }
}

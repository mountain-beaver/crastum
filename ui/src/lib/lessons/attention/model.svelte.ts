// State of the attention model: which word asks, the last word of the sentence, the question arrow
// of «it», the mask and the head on screen.
import { clamp, snap, type Vec } from '../vectors/plane'
import { START, type LessonModel } from '../types'
import { BOX, CAT, FIT, IT, mixOf, Q_MAX, Q_START, row, scores, sharesOf, SIZE, top, writing, type Ending, type Head } from './math'

export type Section = 'look' | 'ask' | 'score' | 'later' | 'heads'
export type Reply = 'cat' | 'box' | 'wait'
type Scene = Section | typeof START

const SCENES: readonly string[] = [START, 'look', 'ask', 'score', 'later', 'heads']

export class AttentionModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  /** The end of the sentence has been uncovered. */
  guessed = $state(false)
  word = $state(IT)
  ending: Ending = $state('big')
  head: Head = $state(0)
  /** The question arrow. */
  q: Vec = $state.raw(Q_START)
  /** Words may not look at what comes later. */
  masked = $state(false)
  /** What has been found so far of a goal with two parts. */
  found: ReadonlySet<string> = $state.raw(new Set<string>())
  done = $state(false)
  touched = $state(false)

  readonly taken = $derived(row(this.word, this.ending, this.head))
  readonly scores = $derived(scores(this.q))
  readonly shares = $derived(sharesOf(this.q))
  readonly mix = $derived(mixOf(this.shares))
  /** The row of the grid for the chosen word. */
  readonly seen = $derived(this.masked ? writing(this.word) : row(this.word, 'big'))

  show(scene: string) {
    if (scene === this.scene || !SCENES.includes(scene)) return
    this.scene = scene as Scene
    this.word = IT
    this.ending = 'big'
    this.head = 0
    this.q = Q_START
    this.masked = false
    this.found = new Set()
    this.done = false
    this.touched = false
  }

  guess(option: Reply = 'wait') {
    this.guessed = true
    this.word = IT
    return { reply: option }
  }

  pick(word: number) {
    this.word = clamp(Math.round(word), 0, SIZE)
    this.settle()
  }

  end(ending: Ending) {
    this.ending = ending
    this.settle()
  }

  turnHead(head: Head) {
    this.head = head
    this.settle()
  }

  mask(on: boolean) {
    this.masked = on
    this.settle()
  }

  ask(q: Vec) {
    this.q = [clamp(snap(q[0], 0.5), -Q_MAX, Q_MAX), clamp(snap(q[1], 0.5), -Q_MAX, Q_MAX)]
    this.touched = true
  }

  /** Is what was asked for on screen now? A question arrow counts where it is let go. */
  settle() {
    this.touched = true
    const { scene, word } = this
    if (scene === 'look' && word === SIZE) this.note(this.ending)
    if (scene === 'later' && this.masked && (word === CAT || word === SIZE)) this.note(String(word))
    const met =
      scene === 'look' || scene === 'later' ? this.found.size === 2
      : scene === 'ask' ? this.mix[1] > this.mix[0]
      : scene === 'score' ? this.q[0] === 0 && this.q[1] === 0
      : scene === 'heads' ? word === FIT && top(this.taken) === BOX
      : false
    if (met) this.done = true
  }

  private note(part: string) {
    this.found = new Set([...this.found, part])
  }

  stop() {}
}

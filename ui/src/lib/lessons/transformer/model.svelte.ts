// State of the transformer model: the text being written and the stage that is open, the two sums,
// the layers, the length of the text and the little library.
import { Play } from '../kit/motion.svelte'
import { clamp } from '../vectors/plane'
import { START, type LessonModel } from '../types'
import { END, LAYERS, LENGTH_MAX, LIKELY, LINES_MAX, OPENING, pairs, ranked, run, spread, through } from './math'

export type Section = 'loop' | 'order' | 'add' | 'grow' | 'likely'
export type Reply = 'all' | 'sentence' | 'one'
type Scene = Section | typeof START

const SCENES: readonly string[] = [START, 'loop', 'order', 'add', 'grow', 'likely']
export const STAGES = 5
/** The stage with the shares, where a piece is chosen. */
export const CHOOSE = STAGES - 1
/** What the model writes when it is left to take the largest share every time. */
export const STORY: readonly number[] = [3, 5, 6, END]
/** Two tales and three textbook lines: the model starts out right. */
const TALES = 2
const BOOKS = 3

export class TransformerModel implements LessonModel<Reply> {
  scene: Scene = $state(START)
  guessed = $state(false)
  /** Runs of the opening shown so far. */
  readonly play = new Play()
  text: readonly number[] = $state.raw(OPENING)
  stage = $state(0)
  /** A piece without the largest share was taken. */
  offTop = $state(false)
  placed = $state(true)
  layers = $state(0)
  replace = $state(false)
  length = $state(10)
  tales = $state(TALES)
  books = $state(BOOKS)
  done = $state(false)
  touched = $state(false)

  readonly ended = $derived(this.text[this.text.length - 1] === END)
  /** The run over the text so far; after the full stop, the last one made. */
  readonly run = $derived(run(this.ended ? this.text.slice(0, -1) : this.text))
  readonly trail = $derived(through(this.layers, this.replace))
  readonly pairs = $derived(pairs(this.length))

  show(scene: string) {
    if (scene === this.scene || !SCENES.includes(scene)) return
    this.scene = scene as Scene
    this.play.stop()
    this.play.at = this.guessed ? STORY.length : 0
    this.restart()
    this.placed = true
    this.layers = 0
    this.replace = false
    this.length = 10
    this.tales = TALES
    this.books = BOOKS
    this.done = false
    this.touched = false
  }

  guess(option: Reply = 'one') {
    this.guessed = true
    this.play.start(STORY.length, () => 900)
    return { reply: option }
  }

  restart() {
    this.text = OPENING
    this.stage = 0
    this.offTop = false
  }

  open(stage: number) {
    this.stage = clamp(stage, 0, STAGES - 1)
  }

  /** The chosen piece joins the text, and the loop begins again. */
  choose(piece: number) {
    if (this.ended || this.run.next[piece] < LIKELY) return
    this.touched = true
    if (piece !== ranked(this.run.next)[0]) this.offTop = true
    this.text = [...this.text, piece]
    if (piece !== END) this.stage = 0
    else if (this.scene === 'loop' && this.offTop) this.done = true
  }

  place(on: boolean) {
    this.placed = on
    this.touched = true
    if (this.scene === 'order' && !on) this.done = true
  }

  setLayers(n: number) {
    this.layers = clamp(Math.round(n), 0, LAYERS)
    this.merged()
  }

  setReplace(on: boolean) {
    this.replace = on
    this.merged()
  }

  private merged() {
    this.touched = true
    if (this.scene === 'add' && this.layers > 0 && spread(this.trail[this.layers]) < 0.1) this.done = true
  }

  stretch(n: number) {
    this.length = clamp(Math.round(n), 2, LENGTH_MAX)
    this.touched = true
  }

  /** The learner stopped at this length: passing through it on the way does not count. */
  rest() {
    if (this.scene === 'grow' && this.pairs > 4 * pairs(10) && pairs(this.length - 1) <= 4 * pairs(10)) this.done = true
  }

  stock(tales: number, books: number) {
    this.tales = clamp(Math.round(tales), 0, LINES_MAX)
    this.books = clamp(Math.round(books), 0, LINES_MAX)
    // A library with no line at all has nothing to share out.
    if (this.tales + this.books === 0) this.books = 1
    this.touched = true
    if (this.scene === 'likely' && this.books === 2 && this.tales === 6) this.done = true
  }

  stop() {
    this.play.stop()
  }
}

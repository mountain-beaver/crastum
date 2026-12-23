// Practice › Review: today's FSRS queue (docs/learning.md, "Due queue"), one item at a time.
// The queue, its order (interleaved across topics), the daily limit, the next due time and
// every verdict come from atlas-core through the content port (`reviewQueue`,
// `reviewAnswer`); nothing here schedules or grades. Answers carry the learner's reasoning
// and confidence as separate evidence (D-62).
import type { Answer, QueueEntry, ReviewQueue, ReviewReceipt } from '../../lib/bridge/wire'
import { content } from '../../lib/bridge/content'
import { buildAnswer, emptyDraft, type AnswerDraft } from '../../lib/data/answer'
import { data } from '../../lib/data/app.svelte'
import { errorMessage, expressionMessage } from '../../lib/data/errors'
import { emptyEvidence, evidenceOf, submissionKey, type EvidenceDraft } from '../../lib/data/evidence'
import { SubmitGate } from '../../lib/data/submit'
import { dueText, localDayStart } from '../../lib/format'
import { spoken, t, type Say } from '../../lib/i18n'
import { explorerScene } from '../lesson/session'
import { wrongText } from '../lesson/format'
import { lessonThread, type LessonThread } from '../lesson/state.svelte'
import { topicOfPack } from './practice.svelte'

/** Why an item is in the queue, in the learner's words. */
export function reasonLine(item: QueueEntry): string {
  if (item.reason === 'repair') return t('practice.reviews.why.repair', { n: item.occurrences ?? 2 })
  if (item.kind === 'delayed_transfer' || item.reason === 'transfer') return t('practice.reviews.why.transfer')
  return t('practice.reviews.why.due')
}

/** The repair of a wrong answer, in the learner's words (the core's misconception repair first). */
export const repairOf = (r: ReviewReceipt): string => r.misconception?.repair ?? wrongText(r.feedback)

/** The answered item and the core's receipt, until the learner moves on. */
export interface Answered {
  item: QueueEntry
  receipt: ReviewReceipt
  answer: Answer
}

/**
 * What an answer came to, in the grades the core gives in Review: it takes no hints here, so
 * nothing is ever "assisted". `picked` is a right answer chosen from options (`weak_first_try`).
 */
export type Outcome = 'first' | 'picked' | 'transfer' | 'again'

export function outcomeOf(r: ReviewReceipt): Outcome {
  if (!r.correct) return 'again'
  if (r.grade === 'delayed_transfer') return 'transfer'
  return r.grade === 'weak_first_try' ? 'picked' : 'first'
}

class ReviewStore {
  queue: ReviewQueue | null = $state.raw(null)
  /** Why the queue could not be read. */
  loadError: string | null = $state(null)
  loading = $state(false)
  /** The item on screen and what the learner entered for it. */
  draft: AnswerDraft = $state(emptyDraft({ kind: 'integer' }))
  evidence: EvidenceDraft = $state(emptyEvidence())
  /** The explorer a scene item is answered in. */
  scene: LessonThread | null = $state(null)
  answered: Answered | null = $state.raw(null)
  /**
   * Today's answers of this window, oldest first. The core counts every answer of the day
   * (`answered_today`) but does not list them, so answers from before a reload are only counted.
   */
  history: readonly Answered[] = $state.raw([])
  /** The learner's day `history` belongs to. */
  #day = 0
  /** Why the last answer was not taken. */
  #error: Say | null = $state.raw(null)
  get error(): string | null {
    return spoken(this.#error)
  }
  set error(say: Say | null) {
    this.#error = say
  }
  busy = $state(false)
  announcement = $state('')
  readonly gate = new SubmitGate()
  /** The item the controls were prepared for (null: prepare again). */
  #shown: string | null = null
  /** Counts resets: a read that started before one is dropped. */
  #gen = 0

  /** The item to answer now: the head of the queue (null while a verdict is on screen). */
  get current(): QueueEntry | null {
    return this.answered ? null : (this.queue?.items[0] ?? null)
  }

  /** The read in flight, shared by everyone who asks while it runs. */
  #inflight: Promise<void> | null = null

  /** Reads today's queue again (on opening the tab, after an answer). */
  load(): Promise<void> {
    if (this.#inflight) return this.#inflight
    const p = this.#read().finally(() => {
      if (this.#inflight === p) this.#inflight = null
    })
    this.#inflight = p
    return p
  }

  async #read() {
    const gen = this.#gen
    this.loading = true
    this.loadError = null
    try {
      const now = new Date(Date.now())
      this.#turnDay(now)
      const q = await data.attempt((p) => p.reviewQueue({ day_start_utc: localDayStart(now) }))
      // A queue read for a profile that was replaced meanwhile is not shown.
      if (gen !== this.#gen) return
      this.queue = q
      this.#prepare()
    } catch (e) {
      if (gen === this.#gen) this.loadError = errorMessage(e).body
    } finally {
      if (gen === this.#gen) this.loading = false
    }
  }

  /** A new day starts an empty history; says whether the day has turned. */
  #turnDay(now: Date): boolean {
    const day = localDayStart(now)
    if (day === this.#day) return false
    this.#day = day
    this.history = []
    return true
  }

  /** The window is looked at again: a queue of an earlier day is read anew (a verdict stays). */
  wake() {
    if (this.queue && !this.answered && !this.busy && localDayStart(new Date(Date.now())) !== this.#day) void this.load()
  }

  /** Fresh controls for the head of the queue (kept while the same item stays on screen). */
  #prepare() {
    // A verdict on screen keeps its explorer; next() prepares the item after it.
    if (this.answered) return
    const item = this.current
    const key = item ? `${item.pack}/${item.task}/${item.kind}` : ''
    if (key === this.#shown) return
    this.#shown = key
    this.draft = emptyDraft(item?.task_view.input ?? { kind: 'integer' })
    this.evidence = emptyEvidence()
    this.error = null
    this.gate.reset()
    const topic = item && item.task_view.input.kind === 'scene' ? topicOfPack(item.pack) : null
    this.scene = topic ? lessonThread(`review-${item?.pack}-${item?.task}`, content.topic(topic) ?? null) : null
  }

  /** Sends the answer once (idempotent per client event); the core grades it at once. */
  async answer() {
    const item = this.current
    if (!item || this.busy) return
    const built = buildAnswer(item.task_view.input, this.draft, this.scene ? explorerScene(this.scene) : null)
    if (!built.ok) {
      const { error } = built
      this.error = () => t(error)
      return
    }
    const answer = built.answer
    if (this.gate.graded(submissionKey({ item: [item.pack, item.task, item.kind], answer }, undefined))) return
    const evidence = evidenceOf(this.evidence)
    const gen = this.#gen
    this.busy = true
    this.error = null
    try {
      const out = await this.gate.run(submissionKey({ item: [item.pack, item.task, item.kind], answer }, evidence), (event) =>
        data.attempt((p) =>
          p.reviewAnswer({ pack_id: item.pack, pack_rev: item.pack_rev, task_id: item.task, kind: item.kind, client_event: event, answer, evidence }),
        ),
        submissionKey({ item: [item.pack, item.task, item.kind], answer }, undefined),
      )
      // A verdict for a profile that was replaced meanwhile is not shown.
      if (!out || gen !== this.#gen) return
      this.answered = { item, receipt: out.receipt, answer }
      const turned = this.#turnDay(new Date(Date.now()))
      this.history = [...this.history, this.answered]
      // The count on screen follows the answer; the next read of the queue says the same. A
      // replay (a retry of an answer the store already holds) counts too: the queue on screen
      // was read before that answer, since the item is still in it.
      if (this.queue) this.queue = { ...this.queue, answered_today: turned ? 1 : this.queue.answered_today + 1 }
      const when = dueText(new Date(out.receipt.due_utc), new Date(Date.now()))
      // The verdict is announced whole: what a screen reader user hears is what the screen shows.
      const r = out.receipt
      this.announcement = [t(r.correct ? 'practice.reviews.announce.correct' : 'practice.reviews.announce.wrong', { when }), r.correct ? '' : repairOf(r), r.explanation ?? '']
        .filter(Boolean)
        .join(' ')
    } catch (e) {
      if (gen === this.#gen) this.error = () => expressionMessage(e) ?? errorMessage(e).body
    } finally {
      if (gen === this.#gen) this.busy = false
    }
  }

  /**
   * Leaves the verdict and shows the next item of a fresh queue. The verdict stays until the
   * new queue is in, so the item just answered never shows again while it is read.
   */
  async next() {
    // A read that began before the answer may still hold the answered item: let it end, then
    // read again (a new read always starts after the answer).
    if (this.#inflight) await this.#inflight
    await this.load()
    this.answered = null
    this.#shown = null
    // A queue that could not be read must not show the item just answered: read it again.
    if (this.loadError) this.queue = null
    else this.#prepare()
    if (!this.current && !this.loadError) this.announcement = t('practice.reviews.announce.done')
  }

  /** Forgets everything (after a restore): nothing of the replaced profile stays on screen. */
  reset() {
    this.#gen++
    this.queue = null
    this.loadError = null
    this.loading = false
    this.#inflight = null
    this.draft = emptyDraft({ kind: 'integer' })
    this.evidence = emptyEvidence()
    this.scene = null
    this.answered = null
    this.history = []
    this.error = null
    this.busy = false
    this.announcement = ''
    this.gate.reset()
    this.#shown = null
  }
}

export const review = new ReviewStore()

// Practice › Review: today's FSRS queue (docs/learning.md, "Due queue"), one item at a time.
// The queue, its order (interleaved across topics), the daily limit, the next due time and
// every verdict come from atlas-core through the content port (`reviewQueue`,
// `reviewAnswer`); nothing here schedules or grades. Answers carry the learner's reasoning
// and confidence as separate evidence (D-62).
import type { Scope, WithdrawReason } from '../../lib/bridge/places'
import { toPortError } from '../../lib/bridge/port'
import { places } from '../../lib/data/places.svelte'
import { toast } from '../../lib/ui/toast.svelte'
import type { Answer, AnswerEvidence, NotAskedDetail, InputSpec, QueueEntry, ReviewQueue, ReviewReceipt } from '../../lib/bridge/wire'
import { content } from '../../lib/bridge/content'
import { buildAnswer, describeAnswer, emptyDraft, type AnswerDraft } from '../../lib/data/answer'
import { data } from '../../lib/data/app.svelte'
import { errorMessage, expressionMessage, notAsked } from '../../lib/data/errors'
import { emptyEvidence, evidenceOf, submissionKey, type EvidenceDraft } from '../../lib/data/evidence'
import { SubmitGate } from '../../lib/data/submit'
import { otherOf, returnTail } from '../../lib/data/task-text'
import { dueText, localDayStart } from '../../lib/format'
import { stripMarks } from '../../lib/ui/meaning'
import { spoken, t, type Say } from '../../lib/i18n'
import { explorerScene } from '../lesson/session'
import { wrongText } from '../lesson/format'
import { lessonThread, type LessonThread } from '../lesson/state.svelte'
import { topicOfPack } from './practice.svelte'

/** Why an item is in the queue, in the learner's words. */
export function reasonLine(item: QueueEntry): string {
  if (item.reason === 'ahead') return t('practice.reviews.why.ahead')
  if (item.reason === 'repair') return t('practice.reviews.why.repair', { n: item.occurrences ?? 2 })
  if (item.kind === 'delayed_transfer' || item.reason === 'transfer') return t('practice.reviews.why.transfer')
  return t('practice.reviews.why.due')
}

/** The repair of a wrong answer, in the learner's words (the core's misconception repair first). */
export function repairOf(r: ReviewReceipt, input?: InputSpec): string {
  if (r.feedback.kind === 'not_known') return ''
  if (r.misconception) return r.misconception.repair
  // Review takes one answer: nothing here may say "try again".
  if (input?.kind !== 'text' && r.feedback.kind === 'wrong_value') return t('practice.reviews.wrongValue')
  if (r.feedback.kind === 'wrong_choice') return t('practice.reviews.wrongChoice')
  return wrongText(r.feedback, input)
}

/** The right answer of a wrong one as the learner reads it ('' when there is none to show). */
export function rightText(r: ReviewReceipt, input: InputSpec): string {
  if (r.correct || !r.expected) return ''
  const unit = input.kind === 'numeric' && input.unit ? ` ${input.unit}` : ''
  return describeAnswer(r.expected, input) + unit
}

/** The answered item and the core's receipt, until the learner moves on. */
export interface Answered {
  item: QueueEntry
  receipt: ReviewReceipt
  answer: Answer
  /** Confidence as sent with the answer (1..5); absent when none was sent. */
  confidence?: number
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

/**
 * The receipt with the day the item really comes back: the test of its folder may bring it back
 * sooner than its own schedule. A list that cannot be read leaves the schedule's day.
 */
async function withFolderTest(item: QueueEntry, r: ReviewReceipt): Promise<ReviewReceipt> {
  if (!places.port || !places.folders.some((f) => f.test_date)) return r
  await places.refresh()
  const row = places.skills.find((s) => s.pack_id === item.pack && s.task_id === item.task)
  return row && row.due_utc < r.due_utc ? { ...r, due_utc: row.due_utc } : r
}

function readQueue(now: Date, scope?: Scope, ahead = false) {
  const request = {
    day_start_utc: localDayStart(now),
    ...(places.port && scope ? { scope, ahead } : {}),
  }
  return data.attempt(port => port.reviewQueue(request))
}

class ReviewStore {
  scope = $state.raw<Scope>()
  ahead = $state(false)
  #portion: Set<string> | null = null

  /** A missed task opened from the plan: it alone is asked, before its day if need be. */
  only = $state.raw<{ pack: string; task: string } | null>(null)

  /** The next read asks for one missed task; what was on screen goes. */
  redo(pack: string, task: string) {
    if (this.busy) return
    this.#gen++
    this.#inflight = null
    this.scope = undefined
    this.ahead = false
    this.#portion = null
    this.queue = null
    this.answered = null
    this.#shown = null
    this.only = { pack, task }
  }

  /**
   * The queue with only the task of `redo`. Read as of a day that has just begun, so that the
   * day's limit does not hide it. A miss of today is not asked for here: the core says which
   * slip can be opened, and that one waits for tomorrow (D-113).
   */
  async #one(now: Date, only: { pack: string; task: string }) {
    const today = await readQueue(now)
    const early = await data.attempt((p) => p.reviewQueue({ day_start_utc: now.getTime() - 1, limit: 200 }))
    const items = early.items.filter((i) => i.pack === only.pack && i.task === only.task)
    if (items.length) return { ...today, items }
    this.only = null
    return today
  }

  async select(scope?: Scope, ahead = false) {
    if (this.busy || this.answered) return
    this.only = null
    const gen = this.#gen
    if (this.#inflight) await this.#inflight
    if (gen !== this.#gen) return
    this.scope = places.port ? scope : undefined
    this.ahead = !!this.scope && ahead
    this.#portion = null
    this.queue = null
    await this.load()
  }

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
  /** The last typed answer was close and not taken as an attempt; gone on the next edit. */
  near: NotAskedDetail['why'] | null = $state(null)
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

  /** The queue of the chosen place; a folder that is gone means everything together again. */
  async #ask(now: Date) {
    if (this.only) return this.#one(now, this.only)
    try {
      if (this.ahead && !this.#portion) {
        // Before a test what is due comes first; the core's `ahead` leaves today's queue out.
        const due = await readQueue(now, this.scope)
        if (due.items.length) {
          this.ahead = false
          return due
        }
      }
      return await readQueue(now, this.scope, this.ahead)
    } catch (e) {
      if (!this.scope || toPortError(e).code !== 'not_found') throw e
      this.scope = undefined
      this.ahead = false
      return readQueue(now)
    }
  }

  async #read() {
    const gen = this.#gen
    this.loading = true
    this.loadError = null
    try {
      const now = new Date(Date.now())
      this.#turnDay(now)
      const q = await this.#ask(now)
      // A queue read for a profile that was replaced meanwhile is not shown.
      if (gen !== this.#gen) return
      if (this.ahead) {
        const key = (item: QueueEntry) => JSON.stringify([item.pack, item.task])
        this.#portion ??= new Set(q.items.slice(0, 8).map(key))
        if (this.answered) this.#portion.delete(key(this.answered.item))
        this.queue = { ...q, items: q.items.filter(item => this.#portion?.has(key(item))) }
      } else this.queue = q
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
    const key = item ? `${item.pack}/${item.task}/${item.kind}/${item.variant}` : ''
    if (key === this.#shown) return
    this.#shown = key
    this.draft = emptyDraft(item?.task_view.input ?? { kind: 'integer' })
    this.evidence = emptyEvidence()
    this.error = null
    this.near = null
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
    await this.#submit(item, built.answer, evidenceOf(this.evidence))
  }

  /** Submits "I don't know" with no evidence at all (the host refuses evidence on unknown). */
  async unknown() {
    const item = this.current
    if (!item || this.busy) return
    await this.#submit(item, { kind: 'unknown' }, undefined)
  }

  async #submit(item: QueueEntry, answer: Answer, evidence: AnswerEvidence | undefined) {
    if (this.gate.graded(submissionKey({ item: [item.pack, item.task, item.kind, item.variant], answer }, undefined))) return
    const gen = this.#gen
    this.busy = true
    this.error = null
    this.near = null
    try {
      const out = await this.gate.run(
        submissionKey({ item: [item.pack, item.task, item.kind, item.variant], answer }, evidence),
        (event) =>
          data.attempt((p) =>
            p.reviewAnswer({
              pack_id: item.pack,
              pack_rev: item.pack_rev,
              task_id: item.task,
              kind: item.kind,
              variant: item.variant,
              client_event: event,
              answer,
              ...(evidence ? { evidence } : {}),
            }),
          ),
        submissionKey({ item: [item.pack, item.task, item.kind, item.variant], answer }, undefined),
      )
      // A verdict for a profile that was replaced meanwhile is not shown.
      if (!out || gen !== this.#gen) return
      const r = await withFolderTest(item, out.receipt)
      if (gen !== this.#gen) return
      this.answered = evidence?.confidence !== undefined ? { item, receipt: r, answer, confidence: evidence.confidence } : { item, receipt: r, answer }
      const turned = this.#turnDay(new Date(Date.now()))
      this.history = [...this.history, this.answered]
      // The count on screen follows the answer; the next read of the queue says the same. A
      // replay (a retry of an answer the store already holds) counts too: the queue on screen
      // was read before that answer, since the item is still in it.
      if (this.queue) this.queue = { ...this.queue, answered_today: turned ? 1 : this.queue.answered_today + 1 }
      this.announcement = this.#verdictLine(item, r, answer)
    } catch (e) {
      if (gen !== this.#gen) return
      const why = notAsked(e)
      if (why) this.near = why
      else this.error = () => expressionMessage(e) ?? errorMessage(e).body
    } finally {
      if (gen === this.#gen) this.busy = false
    }
  }

  #verdictLine(item: QueueEntry, r: ReviewReceipt, answer: Answer): string {
    const when = dueText(new Date(r.due_utc), new Date(Date.now()))
    // The verdict is announced whole: what a screen reader user hears is what the screen shows.
    const tail = returnTail(otherOf(item.task_view))
    // The right answer is read as it is written: a `*` of a formula is not a mark.
    const right = rightText(r, item.task_view.input)
    const notKnown = answer.kind === 'unknown' || r.feedback.kind === 'not_known'
    const lead = notKnown
      ? `${t('common.answer.unknown')}. ${when}${tail}.`
      : t(r.correct ? 'practice.reviews.announce.correct' : 'practice.reviews.announce.wrong', { when, tail })
    return [
      lead,
      right && `${t('lesson.hint.answer')}: ${right}.`,
      ...[r.correct ? '' : repairOf(r, item.task_view.input), r.explanation ?? ''].map((line) => stripMarks(line)),
    ]
      .filter(Boolean)
      .join(' ')
  }

  /** Moves on after the current or just-answered task was withdrawn from review. */
  async withdraw(pack?: string, task?: string) {
    if (this.#inflight) await this.#inflight
    const target = pack && task ? { pack, task } : (this.answered?.item ?? this.current)
    if (target && this.#portion) this.#portion.delete(JSON.stringify([target.pack, target.task]))
    this.only = null
    await this.load()
    this.answered = null
    this.#shown = null
    if (this.loadError) this.queue = null
    else this.#prepare()
    if (!this.current && !this.loadError) this.announcement = t('practice.reviews.announce.done')
  }

  /**
   * Leaves the verdict and shows the next item of a fresh queue. The verdict stays until the
   * new queue is in, so the item just answered never shows again while it is read.
   */
  async next() {
    // A read that began before the answer may still hold the answered item: let it end, then
    // read again (a new read always starts after the answer).
    if (this.#inflight) await this.#inflight
    this.only = null
    await this.load()
    this.answered = null
    this.#shown = null
    // A queue that could not be read must not show the item just answered: read it again.
    if (this.loadError) this.queue = null
    else this.#prepare()
    if (!this.current && !this.loadError) this.announcement = t('practice.reviews.announce.done')
  }

  /** Leaving Review: the one task of `redo` was asked for once, and the next visit has the whole queue. */
  leave() {
    if (!this.only || this.busy || this.answered) return
    this.#gen++
    this.#inflight = null
    this.only = null
    this.queue = null
    this.#shown = null
  }

  /** Forgets everything (after a restore): nothing of the replaced profile stays on screen. */
  reset() {
    this.#gen++
    this.only = null
    this.scope = undefined
    this.ahead = false
    this.#portion = null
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
    this.near = null
    this.busy = false
    this.announcement = ''
    this.gate.reset()
    this.#shown = null
  }
}

export const review = new ReviewStore()

/** Single-flight task withdrawal with an undo toast that restores the task. */
export function createWithdraw(
  getRef: () => { pack_id: string; task_id: string },
  onwithdrawn: () => void,
) {
  let busy = false
  return async (reason: WithdrawReason): Promise<boolean> => {
    if (busy) return false
    const port = places.port
    if (!port) {
      toast.show(t('practice.task.withdrawFailed'), { tone: 'alert' })
      return false
    }
    busy = true
    const { pack_id, task_id } = getRef()
    try {
      await port.taskWithdraw({ pack_id, task_id, reason })
      let restoring = false
      toast.show(t('practice.task.withdrawn'), {
        action: {
          label: t('practice.task.restore'),
          run: () => {
            if (restoring) return
            restoring = true
            void port.taskRestore({ pack_id, task_id })
              .then(() => { void places.refresh(); void review.load() })
              .catch(() => { toast.show(t('practice.task.restoreFailed'), { tone: 'alert' }) })
              .finally(() => { restoring = false })
          },
        },
      })
      onwithdrawn()
      return true
    } catch {
      toast.show(t('practice.task.withdrawFailed'), { tone: 'alert' })
      return false
    } finally {
      busy = false
    }
  }
}

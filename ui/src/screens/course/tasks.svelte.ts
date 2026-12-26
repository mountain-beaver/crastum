// The tasks of a lesson: one guided session per task, begun at the first answer or hint. Only
// atlas-core says what is right; this keeps what is on screen and never loses a typed answer.
import { sessionRev } from '../../lib/data/session-rev'
import type { Answer, NotAskedDetail, Receipt, Repair, SessionOpened, TaskView } from '../../lib/bridge/wire'
import { toPortError } from '../../lib/bridge/port'
import { buildAnswer, emptyDraft, type AnswerDraft } from '../../lib/data/answer'
import { data, sessionIdOf, threadIdOf } from '../../lib/data/app.svelte'
import { errorMessage, expressionMessage, notAsked } from '../../lib/data/errors'
import { submissionKey } from '../../lib/data/evidence'
import { newEventId, SubmitGate } from '../../lib/data/submit'
import { inLanguage, t } from '../../lib/i18n'
import { lessonOf, type LessonId } from '../../lib/lessons/registry'
import { wrongText } from '../lesson/format'

/** An answer being given. A class, so the shared input may write its fields. */
class Draft implements AnswerDraft {
  text = $state('')
  key: string | null = $state(null)
  keys: string[] = $state([])
  order: string[] = $state([])
  bool: boolean | null = $state(null)

  constructor(order: string[]) {
    this.order = order
  }
}

export class CourseTask {
  readonly id: string
  readonly #lesson: LessonId
  readonly #gate = new SubmitGate()
  #helpEvent: string | null = null

  session: SessionOpened | null = $state.raw(null)
  readonly draft: AnswerDraft
  /** The last graded answer and what the core said about it. */
  receipt: Receipt | null = $state.raw(null)
  given: Answer | null = $state.raw(null)
  unchanged = $state(false)
  /** Why the last answer was not taken as an attempt. */
  near: NotAskedDetail['why'] | null = $state(null)
  busy = $state(false)
  /** In words, made again when the language changes. */
  error: (() => string) | null = $state.raw(null)

  constructor(lesson: LessonId, id: string) {
    this.#lesson = lesson
    this.id = id
    const view = this.view
    this.draft = new Draft(view ? emptyDraft(view.input).order : [])
  }

  /** The task as the pack shows it, in the language on screen. */
  get view(): TaskView | undefined {
    return data.pack(this.#lesson)?.tasks.find((x) => x.id === this.id)
  }

  readonly finished = $derived(this.session?.view.phase === 'done')
  readonly solved = $derived(this.session?.view.solved === true)
  readonly attempts = $derived(this.session?.view.attempts ?? 0)
  /** It comes back tomorrow (D-113): a miss, or the solution was opened. */
  readonly missed = $derived.by(() => {
    const v = this.session?.view
    if (!v) return false
    return v.outcome === 'solution_viewed' || (v.solved ? v.attempts > 1 : v.attempts > 0)
  })
  /** What the pack says about this wrong answer. */
  readonly repair = $derived.by((): Repair | null => (this.receipt?.correct === false ? this.receipt.misconception : null))
  /** The line beside "Not yet": what the pack says about this mistake, else a word for the kind of answer. */
  get wrongLine(): string {
    if (this.repair) return this.repair.repair
    const input = this.view?.input
    if (input?.kind === 'text') return wrongText(null, input)
    return t(input?.kind === 'choice' ? 'course.task.wrongChoice' : 'course.task.wrongValue')
  }

  get #sessionId() {
    return sessionIdOf(this.#lesson, this.id, 'guided')
  }

  /** Reads the session again, if there is one (the page was opened before; the language changed). */
  async restore() {
    const opened = await data.call((p) => p.sessionOpen({ session_id: this.#sessionId }), { quiet: true })
    if (opened) this.session = opened
    const last = data.receipts(this.#lesson).findLast((r) => r.receipt.session_id === this.#sessionId)
    if (last && !this.finished) this.receipt = last.receipt
  }

  async #begin(): Promise<SessionOpened> {
    if (this.session) return this.session
    const entry = lessonOf(this.#lesson)
    const pack = data.pack(this.#lesson)
    if (!pack) throw toPortError({ code: 'not_found', message: 'pack', retryable: false })
    await data.topicThread(this.#lesson, inLanguage(entry.title), entry.subject)
    const rev = await sessionRev(this.#sessionId, pack.rev)
    this.session = await data.attempt((p) =>
      p.sessionBegin({ thread_id: threadIdOf(this.#lesson), session_id: this.#sessionId, pack_id: pack.id, pack_rev: rev, task_id: this.id, mode: 'guided' }),
    )
    return this.session
  }

  async #reread() {
    const opened = await data.call((p) => p.sessionOpen({ session_id: this.#sessionId }), { quiet: true })
    if (opened) this.session = opened
  }

  #fail(e: unknown) {
    const error = toPortError(e)
    const why = notAsked(error)
    if (why) {
      // Nothing was recorded: an earlier verdict does not speak about what is in the field.
      this.near = why
      this.receipt = null
      return
    }
    const said = errorMessage(error)
    this.error = () => expressionMessage(error) ?? `${said.title} ${said.body}`
  }

  /** Runs one request at a time; what it refuses is shown at the task. */
  async #ask(work: () => Promise<void>) {
    if (this.busy) return
    this.busy = true
    this.error = null
    this.near = null
    try {
      await work()
    } catch (e) {
      this.#fail(e)
    } finally {
      this.busy = false
    }
  }

  submit(): Promise<void> {
    if (this.finished || !this.view) return Promise.resolve()
    const built = buildAnswer(this.view.input, this.draft)
    if (!built.ok) {
      const { error } = built
      this.error = () => t(error)
      return Promise.resolve()
    }
    const { answer } = built
    const key = submissionKey(answer, undefined)
    this.unchanged = this.#gate.graded(key)
    if (this.unchanged) return Promise.resolve()
    return this.#ask(async () => {
      const { view } = await this.#begin()
      const out = await this.#gate.run(key, (event) => data.attempt((p) => p.attemptSubmit({ session_id: view.session_id, client_event: event, answer })))
      if (!out) return
      this.receipt = out.receipt
      this.given = answer
      await this.#reread()
      // The receipts of the thread are what progress and the map are made of.
      await data.call(() => data.refresh(threadIdOf(this.#lesson)), { quiet: true })
    })
  }

  hint(): Promise<void> {
    return this.#ask(async () => {
      const { view } = await this.#begin()
      this.#helpEvent ??= newEventId()
      const event = this.#helpEvent
      await data.attempt((p) => p.hintRequest({ session_id: view.session_id, client_event: event }))
      this.#helpEvent = null
      await this.#reread()
    })
  }

  offer = () => this.#ask(async () => void (this.session = await data.attempt((p) => p.solutionOffer({ session_id: this.#sessionId }))))
  decline = () => this.#ask(async () => void (this.session = await data.attempt((p) => p.solutionDecline({ session_id: this.#sessionId }))))

  confirm(): Promise<void> {
    return this.#ask(async () => {
      this.#helpEvent ??= newEventId()
      const event = this.#helpEvent
      await data.attempt((p) => p.solutionConfirm({ session_id: this.#sessionId, client_event: event }))
      this.#helpEvent = null
      await this.#reread()
    })
  }
}

/** Every task of a lesson, in the order of its sections. */
export class CourseTasks {
  readonly #lesson: LessonId
  readonly list: readonly CourseTask[]
  readonly finished = $derived.by(() => this.list.filter((x) => x.finished).length)
  readonly missed = $derived.by(() => this.list.filter((x) => x.missed))

  constructor(lesson: LessonId, ids: readonly string[]) {
    this.#lesson = lesson
    this.list = ids.map((id) => new CourseTask(lesson, id))
    void this.restore()
  }

  byId(id: string): CourseTask {
    return this.list.find((x) => x.id === id)!
  }

  /** A lesson that was never opened has no sessions to ask for. */
  async restore() {
    if (!data.threadSummary(threadIdOf(this.#lesson))) return
    // What was said about the last answers comes with the thread, in the language it was read in.
    await data.call(() => data.refresh(threadIdOf(this.#lesson)), { quiet: true })
    await Promise.all(this.list.map((x) => x.restore()))
  }
}

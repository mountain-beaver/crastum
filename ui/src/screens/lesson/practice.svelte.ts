// "Check understanding" in a topic: one practice at a time (contract: docs/tutor.md).
//
//   idle -> preparing -> open (one step after another) -> summary
//             preparing <-> consent    the provider's policy asks first
//             preparing  -> failed     no model, no usable tasks, a broken request
//
// A core task runs in a guided session of its own and only atlas-core says whether it was
// solved (the answer path of session.ts). An explain answer is a model's opinion: it is shown,
// never counted as solved and never as added to Review.
//
// A request can be withdrawn at any moment (Cancel, Skip, Close). Its reply is then dropped,
// and a request the host only prepared meanwhile is cancelled there once that reply says so.
import { generatedSessionId } from '../../lib/data/ids'
import { buildAnswer, emptyDraft, type AnswerDraft } from '../../lib/data/answer'
import { data } from '../../lib/data/app.svelte'
import { errorMessage, expressionMessage } from '../../lib/data/errors'
import { submissionKey } from '../../lib/data/evidence'
import { newEventId, SubmitGate } from '../../lib/data/submit'
import { reasonLine } from '../../lib/data/tutor-text'
import { toPortError } from '../../lib/bridge/port'
import { newRequestId, reasonOf, type NetworkLabel, type Preview, type TutorPort } from '../../lib/bridge/tutor'
import type { Practice, PracticeReply, PracticeStep, RubricGrade } from '../../lib/bridge/practice'
import type { Answer, Receipt, SessionOpened } from '../../lib/bridge/wire'
import { t } from '../../lib/i18n'
import { printable } from './chat.svelte'

export type PracticePhase = 'idle' | 'preparing' | 'consent' | 'failed' | 'open' | 'summary'

export interface PracticeOptions {
  port: () => TutorPort | null
  threadId: string
}

/** Longest explain answer the host takes, in code points. */
export const MAX_ANSWER = 4000

export type StepStatus = 'open' | 'done' | 'skipped'

export interface CoreStep {
  kind: 'core'
  status: StepStatus
  task_id: string
  session: SessionOpened | null
  /** The session is being opened. */
  loading: boolean
  draft: AnswerDraft
  /** Why the last action did not work, in the learner's words. */
  error: string | null
  /** The same answer was sent again and not graded. */
  unchanged: boolean
  busy: boolean
  hintBusy: boolean
  /** The verdict of the last receipt. */
  correct: boolean | null
  /** A receipt of the core says the task is solved. */
  solved: boolean
  /** Solved by the first attempt, with no hint. */
  independent: boolean
  /** Solved after at least one hint. */
  helped: boolean
  /** Solved in a way the core schedules: a correction after a wrong pick makes no card. */
  scheduled: boolean
  tried: { receipt: Receipt; answer: Answer }[]
  gate: SubmitGate
  /** Kept after a failed delivery, so a repeat is the same request. */
  hintEvent: string | null
  solutionEvent: string | null
}

export interface ExplainStep {
  kind: 'explain'
  status: StepStatus
  prompt: string
  key_points: string[]
  sample_answer: string
  /** What the learner typed, sent or not. */
  text: string
  /** A comparison is on its way (or waits for consent). */
  grading: boolean
  grade: RubricGrade | null
  /** Why the answer could not be sent (empty, too long). */
  error: string | null
  /** Reason code of a comparison that failed. */
  code: string | null
}

export type StepState = CoreStep | ExplainStep

export interface PracticeSummary {
  /** Core tasks only. */
  total: number
  independent: number
  helped: number
  /** Solved without a hint, but not at the first attempt. */
  retried: number
  skipped: number
  explained: number
  addedToReview: number
}

/** One request to a model: the tasks, or the comparison of one explain answer. */
interface Run {
  id: string
  step: ExplainStep | null
  /** Where the card was before the tasks were asked for. */
  before: { phase: PracticePhase; after: string | null; code: string | null }
  cancelled: boolean
}

type Reply = PracticeReply<Practice | RubricGrade>

export const answerLength = (text: string): number => [...text].length

function makeStep(s: PracticeStep): StepState {
  if (s.kind === 'explain') {
    return { kind: 'explain', status: 'open', prompt: s.prompt, key_points: [...s.key_points], sample_answer: s.sample_answer, text: '', grading: false, grade: null, error: null, code: null }
  }
  return {
    kind: 'core',
    status: 'open',
    task_id: s.task_id,
    session: null,
    loading: false,
    draft: { text: '', key: null, keys: [], order: [], bool: null },
    error: null,
    unchanged: false,
    busy: false,
    hintBusy: false,
    correct: null,
    solved: false,
    independent: false,
    helped: false,
    scheduled: false,
    tried: [],
    gate: new SubmitGate(),
    hintEvent: null,
    solutionEvent: null,
  }
}

/** A refused call in the learner's words: a tutor reason, else the store's or the core's line. */
function problemText(e: unknown): string {
  return expressionMessage(e) ?? (toPortError(e).code === 'tutor' ? reasonLine(reasonOf(e)) : errorMessage(e).body)
}

/** Lives on the thread (window memory): the card can unmount and come back as it was. */
export class PracticeFlow {
  phase: PracticePhase = $state('idle')
  /** The conversation message the card stands under. */
  after: string | null = $state(null)
  /** Reason code while `phase` is `failed`. */
  code: string | null = $state(null)
  practice: Practice | null = $state.raw(null)
  /** What a consent sheet shows, for the tasks and for an explain answer alike. */
  preview: Preview | null = $state.raw(null)
  network: NetworkLabel | null = $state.raw(null)
  /** The steps of `practice` with what the learner did in each. */
  steps: StepState[] = $state([])
  /** The step on the screen. */
  index: number = $state(0)
  readonly options: PracticeOptions
  #run: Run | null = null
  #count = 3

  constructor(options: PracticeOptions) {
    this.options = options
  }

  get step(): StepState | null {
    return this.steps[this.index] ?? null
  }

  get summary(): PracticeSummary {
    const core = this.steps.filter((s) => s.kind === 'core')
    return {
      total: core.length,
      independent: core.filter((s) => s.independent).length,
      helped: core.filter((s) => s.helped).length,
      retried: core.filter((s) => s.solved && !s.helped && !s.independent).length,
      skipped: this.steps.filter((s) => s.status === 'skipped').length,
      explained: this.steps.filter((s) => s.kind === 'explain' && s.grade).length,
      addedToReview: core.filter((s) => s.scheduled).length,
    }
  }

  // ---------------------------------------------------------------- the tasks

  /** Asks for new tasks. The practice on the screen stays until they arrive. */
  async start(after: string | null, count = 3): Promise<void> {
    if (this.phase === 'preparing' || this.phase === 'consent') return
    this.#dropRun()
    const before = { phase: this.phase, after: this.after, code: this.code }
    this.after = after
    this.code = null
    this.#count = Math.min(3, Math.max(1, Math.round(count)))
    const port = this.options.port()
    if (!port || port.host === 'web') return this.#fail('needs_model')
    const run: Run = { id: newRequestId('p'), step: null, before, cancelled: false }
    this.#run = run
    this.phase = 'preparing'
    await this.#follow(run, port, () => port.practiceFromThread({ request_id: run.id, thread_id: this.options.threadId, count: this.#count }))
  }

  /** New tasks under the same message ("Try again", "New questions"). */
  again(): Promise<void> {
    return this.start(this.after, this.#count)
  }

  /** The learner allowed exactly what the sheet showed. */
  async approve(): Promise<void> {
    const run = this.#run
    const preview = this.preview
    if (this.phase !== 'consent' || !run || !preview) return
    this.preview = null
    this.network = null
    this.phase = run.step ? 'open' : 'preparing'
    const port = this.options.port()
    if (!port) return this.#ended(run, 'needs_model')
    await this.#follow(run, port, () => port.practiceApprove({ request_id: preview.request_id, digest: preview.digest }))
  }

  /** Nothing is sent: back to where the learner was, a typed answer included. */
  decline() {
    if (this.phase !== 'consent' || !this.#run) return
    this.#withdraw(this.#run)
  }

  /** Withdraws the request on its way (the tasks, or the comparison of an answer). */
  cancel() {
    if (this.#run) this.#withdraw(this.#run)
  }

  close() {
    this.#dropRun()
    this.phase = 'idle'
    this.after = null
    this.code = null
    this.preview = null
    this.network = null
    this.practice = null
    this.steps = []
    this.index = 0
  }

  async #follow(run: Run, port: TutorPort, call: () => Promise<Reply>) {
    let reply: Reply
    try {
      reply = await call()
    } catch (e) {
      if (this.#run === run) this.#ended(run, reasonOf(e))
      return
    }
    if (this.#run !== run) {
      // Cancel came before the host knew the request: what it prepared since is dropped now.
      if (run.cancelled && reply.route === 'needs_consent') this.#cancelOnHost(port, run.id)
      return
    }
    if (reply.route === 'needs_consent') {
      this.preview = reply.preview
      this.network = reply.network
      this.phase = 'consent'
      return
    }
    if (reply.route === 'unavailable' || reply.value === null) return this.#ended(run, reply.code)
    this.#run = null
    const step = run.step
    if (!step) return this.#open(reply.value as Practice)
    step.grade = reply.value as RubricGrade
    step.grading = false
    step.status = 'done'
    this.phase = 'open'
  }

  /** A request ended without a value. */
  #ended(run: Run, code: string) {
    this.#run = null
    this.preview = null
    this.network = null
    if (run.step) {
      run.step.grading = false
      run.step.code = code === 'cancelled' ? null : code
      this.phase = 'open'
    } else if (code === 'cancelled') this.close()
    else this.#fail(code)
  }

  #fail(code: string) {
    this.code = code
    this.phase = 'failed'
  }

  /** Takes a request back: the card returns to what it showed before it. */
  #withdraw(run: Run) {
    run.cancelled = true
    this.#run = null
    this.preview = null
    this.network = null
    const port = this.options.port()
    if (port) this.#cancelOnHost(port, run.id)
    if (run.step) {
      run.step.grading = false
      this.phase = 'open'
    } else {
      this.phase = run.before.phase
      this.after = run.before.after
      this.code = run.before.code
    }
  }

  #dropRun() {
    if (this.#run) this.#withdraw(this.#run)
  }

  #cancelOnHost(port: TutorPort, id: string) {
    void port.chatCancel({ request_id: id }).catch(() => undefined)
  }

  async #open(practice: Practice) {
    const unusable = !practice.steps.length || (!practice.pack && practice.steps.some((s) => s.kind === 'core'))
    if (unusable) return this.#fail('practice_invalid')
    this.practice = practice
    this.steps = practice.steps.map(makeStep)
    this.phase = 'open'
    await this.#enter(0)
  }

  // ---------------------------------------------------------------- walking through the steps

  async #enter(index: number) {
    this.index = index
    await this.load()
  }

  /** Opens the session of the core task on the screen (again after a failure). */
  async load(): Promise<void> {
    const step = this.step
    const pack = this.practice?.pack
    if (this.phase !== 'open' || step?.kind !== 'core' || step.session || step.loading || !pack) return
    step.error = null
    const port = this.options.port()
    if (!port) {
      step.error = reasonLine('needs_model')
      return
    }
    step.loading = true
    try {
      const opened = await port.practiceBegin({
        thread_id: this.options.threadId,
        session_id: generatedSessionId(pack.pack_id, pack.rev, step.task_id, 'guided'),
        pack_id: pack.pack_id,
        pack_rev: pack.rev,
        task_id: step.task_id,
      })
      step.draft = emptyDraft(opened.view.input)
      step.session = opened
      if (opened.view.solved || opened.view.phase === 'done') {
        step.correct = opened.view.solved
        step.status = 'done'
      }
    } catch (e) {
      step.error = problemText(e)
    } finally {
      step.loading = false
    }
  }

  async next(): Promise<void> {
    const step = this.step
    if (this.phase !== 'open' || !step || step.status === 'open') return
    if (this.index + 1 >= this.steps.length) {
      this.phase = 'summary'
      return
    }
    await this.#enter(this.index + 1)
  }

  async skip(): Promise<void> {
    const step = this.step
    if (this.phase !== 'open' || !step || step.status !== 'open') return
    // An answer on its way may solve the task: it is not skipped under it.
    if (step.kind === 'core' && (step.busy || step.hintBusy)) return
    this.#dropRun()
    step.status = 'skipped'
    await this.next()
  }

  // ---------------------------------------------------------------- answering

  async submit(): Promise<void> {
    const step = this.step
    if (this.phase !== 'open' || !step || step.status !== 'open') return
    if (step.kind === 'explain') await this.#grade(step)
    else await this.#answer(step)
  }

  /** The learner changed the answer: what was said about the earlier one goes. */
  edited() {
    const step = this.step
    if (!step) return
    step.error = null
    if (step.kind === 'core') step.unchanged = false
    else step.code = null
  }

  async #grade(step: ExplainStep) {
    if (step.grading) return
    const answer = printable(step.text).trim()
    step.error = !answer ? t('lesson.check.empty') : answerLength(answer) > MAX_ANSWER ? t('lesson.check.tooLong', { max: MAX_ANSWER }) : null
    if (step.error) return
    step.code = null
    const port = this.options.port()
    if (!port || port.host === 'web') {
      step.code = 'needs_model'
      return
    }
    const run: Run = { id: newRequestId('g'), step, before: { phase: 'open', after: this.after, code: null }, cancelled: false }
    this.#run = run
    step.grading = true
    await this.#follow(run, port, () =>
      port.practiceGrade({ request_id: run.id, thread_id: this.options.threadId, prompt: step.prompt, key_points: [...step.key_points], learner_answer: answer }),
    )
  }

  async #answer(step: CoreStep) {
    const session = step.session
    if (!session || step.busy) return
    const built = buildAnswer(session.view.input, step.draft)
    if (!built.ok) {
      step.unchanged = false
      step.error = t(built.error)
      return
    }
    const answer = built.answer
    const key = submissionKey(answer, undefined)
    if (step.gate.graded(key)) {
      step.unchanged = true
      return
    }
    step.error = null
    step.unchanged = false
    step.busy = true
    const first = session.view.attempts === 0 && step.tried.length === 0
    try {
      const out = await step.gate.run(key, (client_event) =>
        data.attempt((p) => p.attemptSubmit({ session_id: session.view.session_id, client_event, answer })),
      )
      if (!out) return
      const receipt = out.receipt
      if (!step.tried.some((x) => x.receipt.attempt_id === receipt.attempt_id)) step.tried.push({ receipt, answer })
      await this.#refresh(step)
      step.correct = receipt.correct
      const view = step.session!.view
      if (receipt.solved) {
        step.solved = true
        step.scheduled = view.outcome === 'independently_solved' || view.outcome === 'solved_with_help'
        step.helped = receipt.hints_at_submission > 0
        // `attempts` of the fresh view also counts an answer whose reply was lost.
        step.independent = !step.helped && first && receipt.correct === true && view.attempts <= 1
        step.status = 'done'
      } else if (view.phase === 'done') step.status = 'done'
    } catch (e) {
      step.error = problemText(e)
      await this.#refresh(step)
    } finally {
      step.busy = false
    }
  }

  // ---------------------------------------------------------------- help (the ladder of session.ts)

  async requestHint(): Promise<void> {
    await this.#help(async (step, session_id) => {
      const client_event = (step.hintEvent ??= newEventId())
      try {
        await data.attempt((p) => p.hintRequest({ session_id, client_event }))
        step.hintEvent = null
      } catch (e) {
        // A refusal of the core is final for this event: only a failed delivery is repeated.
        if (!toPortError(e).retryable) step.hintEvent = null
        throw e
      }
    })
  }

  async offerSolution(): Promise<void> {
    await this.#help(async (step, session_id) => {
      step.session = await data.attempt((p) => p.solutionOffer({ session_id }))
    })
  }

  async declineSolution(): Promise<void> {
    await this.#help(async (step, session_id) => {
      step.session = await data.attempt((p) => p.solutionDecline({ session_id }))
    })
  }

  async confirmSolution(): Promise<void> {
    await this.#help(async (step, session_id) => {
      const client_event = (step.solutionEvent ??= newEventId())
      try {
        await data.attempt((p) => p.solutionConfirm({ session_id, client_event }))
        step.solutionEvent = null
      } catch (e) {
        if (!toPortError(e).retryable) step.solutionEvent = null
        throw e
      }
    })
  }

  /** One help call at a time; afterwards the session view says what is shown and what is next. */
  async #help(call: (step: CoreStep, sessionId: string) => Promise<void>) {
    const step = this.step
    if (this.phase !== 'open' || step?.kind !== 'core' || step.status !== 'open' || !step.session || step.hintBusy) return
    step.hintBusy = true
    try {
      await call(step, step.session.view.session_id)
      step.error = null
    } catch (e) {
      step.error = problemText(e)
    } finally {
      await this.#refresh(step)
      step.hintBusy = false
    }
  }

  /** Reads the session again; a failure to read it leaves what is shown. */
  async #refresh(step: CoreStep) {
    const session = step.session
    if (!session) return
    const opened = await data.call((p) => p.sessionOpen({ session_id: session.view.session_id }), { quiet: true })
    if (!opened || !step.session || opened.view.attempts < step.session.view.attempts) return
    step.session = opened
    if (opened.view.outcome === 'solution_viewed') step.status = 'done'
  }
}

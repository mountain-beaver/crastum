// "Check understanding" in a topic: one practice at a time (contract: docs/tutor.md).
//
//   idle -> preparing -> open (one step after another) -> summary
//             preparing  -> failed     no model, no usable tasks, a broken request
//
// A core task runs in a guided session of its own and only atlas-core says whether it was
// solved (the answer path of session.ts). An explain answer is a model's opinion: it is shown,
// never counted as solved and never as added to Review.
//
// A request can be withdrawn at any moment (Cancel, Skip, Close): the host is told to stop
// and whatever still comes back is dropped.
import { generatedSessionId } from '../../lib/data/ids'
import { buildAnswer, emptyDraft, type AnswerDraft } from '../../lib/data/answer'
import { data } from '../../lib/data/app.svelte'
import { places } from '../../lib/data/places.svelte'
import { errorMessage, expressionMessage, notAsked } from '../../lib/data/errors'
import { submissionKey } from '../../lib/data/evidence'
import { commonOther, otherOf, type Other } from '../../lib/data/task-text'
import { newEventId, SubmitGate } from '../../lib/data/submit'
import { reasonLine } from '../../lib/data/tutor-text'
import type { PlacesPort } from '../../lib/bridge/places'
import { toPortError } from '../../lib/bridge/port'
import { newRequestId, reasonOf, type TutorPort } from '../../lib/bridge/tutor'
import type { Practice, PracticeReply, PracticeStep, RubricGrade } from '../../lib/bridge/practice'
import type { Answer, NotAskedDetail, Receipt, SessionOpened } from '../../lib/bridge/wire'
import { t } from '../../lib/i18n'
import { stripMarks } from '../../lib/ui/meaning'
import { asidePut, eraseCheckAside } from './aside'
import { clip, printable } from './chat.svelte'
import { activeCoreSteps, hydrateCheckSteps, keptPointsOf, openSnapshotSessions, parseCheckSnapshot, pointsOfPractice, snapshotPractice, summarizePractice, type CheckSnapshot } from './practice-kept'

export type PracticePhase = 'idle' | 'preparing' | 'failed' | 'open' | 'summary'

export interface PracticeOptions {
  port: () => TutorPort | null
  threadId: string
  places?: () => PlacesPort | null
}

/** Longest request for a task the host takes, in code points (crates/tutor/src/practice). */
const MAX_ASK = 2000

/** Longest explain answer the host takes, in code points. */
export const MAX_ANSWER = 4000

export type StepStatus = 'open' | 'done' | 'skipped' | 'withdrawn'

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
  /** The last typed answer was close and not taken as an attempt; gone on the next edit. */
  near: NotAskedDetail['why'] | null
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
  /** A wrong answer was recorded or the solution was shown: it comes back tomorrow (D-113). */
  missed: boolean
  /** It is in Review: missed, or solved in a way the core schedules. */
  scheduled: boolean
  tried: { receipt: Receipt; answer: Answer }[]
  gate: SubmitGate
  /** Kept after a failed delivery, so a repeat is the same request. */
  hintEvent: string | null
  solutionEvent: string | null
  /** Skip after a miss has already asked for the solution once. */
  revealTried: boolean
}

export interface ExplainStep {
  kind: 'explain'
  status: StepStatus
  prompt: string
  key_points: string[]
  sample_answer: string
  /** What the learner typed, sent or not. */
  text: string
  /** A comparison is on its way. */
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
  /** Missed or solution shown: comes back tomorrow. */
  tomorrow: number
  /** Solved alone at the first attempt. */
  holds: number
  /** Skipped without an answer: nothing of it goes to Review. */
  leftOut: number
}

/** `compared`: only explained in the learner's own words, which a model judged; never proof. */
export type PointFate = 'solved' | 'tomorrow' | 'compared' | 'open'

export interface PracticePoint {
  text: string
  fate: PointFate
}

/** One request to a model: the tasks, or the comparison of one explain answer. */
interface Run {
  id: string
  step: ExplainStep | null
  /** Where the card was before the tasks were asked for. */
  before: { phase: PracticePhase; after: string | null; code: string | null }
}

type Reply = PracticeReply<Practice | RubricGrade>

/**
 * Whether the session holds a miss (D-113): a shown solution, or an attempt besides the one
 * that solved it. A close answer records no attempt, so it is none.
 */
const missedIn = (view: SessionOpened['view']): boolean => view.outcome === 'solution_viewed' || view.attempts > (view.solved ? 1 : 0)

/** Brings `missed` and `scheduled` up to what the session records; a miss is never taken back. */
function account(step: CoreStep) {
  const view = step.session?.view
  if (!view) return
  step.missed ||= missedIn(view)
  step.scheduled ||= step.missed || view.outcome === 'independently_solved' || view.outcome === 'solved_with_help'
}

/** What the finished step says about Review; null when there is nothing to say. */
export type Return = 'tomorrow' | 'holds' | 'later' | null

export function returnOf(step: CoreStep): Return {
  if (step.status !== 'done') return null
  if (step.missed) return 'tomorrow'
  if (!step.scheduled) return null
  return step.independent ? 'holds' : 'later'
}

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
    near: null,
    busy: false,
    hintBusy: false,
    correct: null,
    solved: false,
    independent: false,
    helped: false,
    missed: false,
    scheduled: false,
    tried: [],
    gate: new SubmitGate(),
    hintEvent: null,
    solutionEvent: null,
    revealTried: false,
  }
}

/** A refused call in the learner's words: a tutor reason, else the store's or the core's line. */
function problemText(e: unknown): string {
  return expressionMessage(e) ?? (toPortError(e).code === 'tutor' ? reasonLine(reasonOf(e)) : errorMessage(e).body)
}

/** A second press on Skip must not pass the answer it has just shown (as in Review). */
const HOLD_MS = 600

/** Lives on the thread (window memory): the card can unmount and come back as it was. */
export class PracticeFlow {
  phase: PracticePhase = $state('idle')
  /** The conversation message the card stands under. */
  after: string | null = $state(null)
  /** Reason code while `phase` is `failed`. */
  code: string | null = $state(null)
  practice: Practice | null = $state.raw(null)
  /** The steps of `practice` with what the learner did in each. */
  steps: StepState[] = $state([])
  /** The step on the screen. */
  index: number = $state(0)
  /** The points of this practice have been saved to notes. */
  saved: boolean = $state(false)
  /** Saving the points to notes is on its way. */
  saving: boolean = $state(false)
  /** Summary takeaways were written to the thread's `points` aside. */
  pointsSaved: boolean = $state(false)
  readonly options: PracticeOptions
  #run: Run | null = null
  /** Until then Next does nothing: it stands where Skip was. */
  #hold = 0
  #count = 3
  #ask: string | undefined
  /** The request that waits until the answer being graded is in. */
  #next: { after: string | null; count: number; ask: string | undefined } | null = null
  #restoreSeq = 0
  #pointsWritten: string | null = null
  #pointsPending: string | null = null
  #pointsSeq = 0

  constructor(options: PracticeOptions) {
    this.options = options
  }

  #places(): PlacesPort | null {
    return this.options.places ? this.options.places() : places.port
  }

  /** What is different when the missed or the held tasks come back, when they all agree. */
  otherOfAll(kind: 'tomorrow' | 'holds'): Other {
    const core = activeCoreSteps(this.steps)
    const back = core.filter((s) => (kind === 'tomorrow' ? s.missed : s.independent && !s.missed))
    return commonOther(back.map((s) => otherOf(s.session?.task)))
  }

  get step(): StepState | null {
    return this.steps[this.index] ?? null
  }

  get summary(): PracticeSummary {
    return summarizePractice(this.steps)
  }

  /** Points to remember from this practice and what became of each. */
  get points(): PracticePoint[] {
    return pointsOfPractice(this.practice, this.steps)
  }

  /** Writes summary takeaways to the thread's `points` aside; skips when there are no takeaways. */
  async syncPoints(): Promise<boolean> {
    if (this.phase !== 'summary') return false
    const kept = keptPointsOf(this.points)
    if (!kept.length) return false
    const json = JSON.stringify(kept)
    if (this.#pointsWritten === json) return this.pointsSaved
    if (this.#pointsPending === json) return false
    const current = this.practice
    const seq = ++this.#pointsSeq
    this.#pointsPending = json
    this.pointsSaved = false
    const ok = await asidePut(this.options.threadId, 'points', kept, this.#places())
    if (this.#pointsPending === json) this.#pointsPending = null
    if (seq !== this.#pointsSeq || this.practice !== current || this.phase !== 'summary') return false
    if (ok) {
      this.#pointsWritten = json
      this.pointsSaved = true
    }
    return ok
  }

  /** Saves the points to the topic's notes once for this practice. */
  async savePoints(save: (text: string) => Promise<boolean>): Promise<boolean> {
    if (this.saving || this.saved || !this.points.length) return false
    const current = this.practice
    const text = [t('lesson.check.points'), ...this.points.map((p) => `- ${stripMarks(p.text)}`)].join('\n')
    this.saving = true
    let ok = false
    try {
      ok = await save(text)
    } catch {
      ok = false
    } finally {
      if (this.practice === current) this.saving = false
    }
    if (ok && this.practice === current) this.saved = true
    return ok
  }

  // ---------------------------------------------------------------- the tasks

  /** Tasks whose solution was shown: finished with help. */
  get viewed(): number {
    return this.steps.filter((s) => s.kind === 'core' && s.status !== 'withdrawn' && s.session?.view.outcome === 'solution_viewed').length
  }

  /**
   * Asks for new tasks. The practice on the screen stays until they arrive. `ask` is what the
   * learner wrote when they asked for a task in the chat.
   */
  async start(after: string | null, count = 3, ask?: string): Promise<void> {
    if (this.phase === 'preparing') return
    this.#restoreSeq += 1
    this.#dropRun()
    const before = { phase: this.phase, after: this.after, code: this.code }
    this.after = after
    this.code = null
    this.#count = Math.min(3, Math.max(1, Math.round(count)))
    this.#ask = ask === undefined ? undefined : clip(printable(ask), MAX_ASK)
    const port = this.options.port()
    if (!port || port.host === 'web') return this.#fail('needs_model')
    const run: Run = { id: newRequestId('p'), step: null, before }
    this.#run = run
    this.phase = 'preparing'
    const asked = this.#ask ? { ask: this.#ask } : {}
    await this.#follow(run, () => port.practiceFromThread({ request_id: run.id, thread_id: this.options.threadId, count: this.#count, ...asked }))
  }

  /**
   * The learner asked for another task while this check is open: it ends (what is unanswered
   * counts as skipped) and new tasks are asked for. An answer being graded is waited for.
   */
  replace(after: string | null, count: number, ask: string) {
    this.#next = { after, count, ask }
    this.#goOn()
  }

  #goOn() {
    const next = this.#next
    if (!next || this.steps.some((s) => (s.kind === 'core' ? s.busy : s.grading))) return
    this.#next = null
    this.#dropRun()
    if (this.steps.length) {
      for (const step of this.steps) if (step.status === 'open') step.status = 'skipped'
      this.phase = 'summary'
      void this.syncPoints()
    }
    void this.start(next.after, next.count, next.ask)
  }

  /** New tasks under the same message ("Try again", "New questions"). */
  again(): Promise<void> {
    return this.start(this.after, this.#count, this.#ask)
  }

  /** Withdraws the request on its way (the tasks, or the comparison of an answer). */
  cancel() {
    if (this.#run) this.#withdraw(this.#run)
  }

  close() {
    this.#restoreSeq += 1
    this.#next = null
    this.#dropRun()
    const had = this.phase === 'open' || this.phase === 'summary' || this.practice !== null
    this.phase = 'idle'
    this.after = null
    this.code = null
    this.practice = null
    this.steps = []
    this.index = 0
    this.saved = false
    this.saving = false
    this.#resetPoints()
    if (had) eraseCheckAside(this.options.threadId, this.#places())
  }

  snapshot(): CheckSnapshot | null {
    return snapshotPractice(this)
  }

  /** Restores from an untrusted aside value; re-reads core sessions so the core's view wins. */
  async restore(raw: unknown): Promise<boolean> {
    if (this.phase !== 'idle') return false
    const snap = parseCheckSnapshot(raw)
    if (!snap) return false
    const my = ++this.#restoreSeq
    const opened = await openSnapshotSessions(snap, (id) => data.call((p) => p.sessionOpen({ session_id: id }), { quiet: true }))
    if (my !== this.#restoreSeq || this.phase !== 'idle') return false
    if (!opened) {
      eraseCheckAside(this.options.threadId, this.#places())
      return false
    }
    this.practice = snap.practice
    this.steps = hydrateCheckSteps(snap, opened)
    this.index = snap.index
    this.after = snap.after
    this.saved = snap.saved
    this.saving = false
    this.code = null
    this.#resetPoints()
    this.phase = snap.phase
    if (this.phase === 'summary') void this.syncPoints()
    else if (this.step?.kind === 'core' && !this.step.session && this.step.status === 'open') await this.load()
    return true
  }

  #resetPoints() {
    this.pointsSaved = false
    this.#pointsWritten = null
    this.#pointsPending = null
    this.#pointsSeq += 1
  }

  async #follow(run: Run, call: () => Promise<Reply>) {
    let reply: Reply
    try {
      reply = await call()
    } catch (e) {
      if (this.#run === run) this.#ended(run, reasonOf(e))
      return
    }
    if (this.#run !== run) return
    if (reply.route === 'unavailable' || reply.value === null) return this.#ended(run, reply.code)
    this.#run = null
    const step = run.step
    if (!step) return this.#open(reply.value as Practice)
    step.grade = reply.value as RubricGrade
    step.grading = false
    step.status = 'done'
    this.phase = 'open'
    this.#goOn()
  }

  /** A request ended without a value. */
  #ended(run: Run, code: string) {
    this.#run = null
    if (run.step) {
      run.step.grading = false
      run.step.code = code === 'cancelled' ? null : code
      this.phase = 'open'
      this.#goOn()
    } else if (code === 'cancelled') this.close()
    else this.#fail(code)
  }

  #fail(code: string) {
    this.code = code
    this.phase = 'failed'
  }

  /** Takes a request back: the card returns to what it showed before it. */
  #withdraw(run: Run) {
    this.#run = null
    void this.options.port()?.chatCancel({ request_id: run.id }).catch(() => undefined)
    if (run.step) {
      run.step.grading = false
      this.phase = 'open'
      this.#goOn()
    } else {
      this.phase = run.before.phase
      this.after = run.before.after
      this.code = run.before.code
    }
  }

  #dropRun() {
    if (this.#run) this.#withdraw(this.#run)
  }

  async #open(practice: Practice) {
    const unusable = !practice.steps.length || (!practice.pack && practice.steps.some((s) => s.kind === 'core'))
    if (unusable) return this.#fail('practice_invalid')
    this.practice = practice
    this.steps = practice.steps.map(makeStep)
    this.saved = false
    this.saving = false
    this.#resetPoints()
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
      account(step)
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
    if (Date.now() < this.#hold) return
    if (this.index + 1 >= this.steps.length) {
      this.phase = 'summary'
      void this.syncPoints()
      return
    }
    await this.#enter(this.index + 1)
  }

  /** Closes a withdrawn core task: keeps recorded history, excludes it from totals, moves on. */
  async withdraw(step: StepState | null = this.step): Promise<void> {
    if (step?.kind !== 'core' || step.status === 'withdrawn' || !this.steps.includes(step)) return
    step.status = 'withdrawn'
    // The learner went on while the store answered: only the totals change.
    if (this.phase !== 'open' || step !== this.step) return
    this.#hold = 0
    if (this.index + 1 >= this.steps.length) {
      this.phase = 'summary'
      void this.syncPoints()
      return
    }
    await this.#enter(this.index + 1)
  }

  async skip(): Promise<void> {
    const step = this.step
    if (this.phase !== 'open' || !step || step.status !== 'open') return
    // An answer on its way may solve the task: it is not skipped under it.
    if (step.kind === 'core' && (step.busy || step.hintBusy)) return
    // After a miss the try is over: the right answer is shown beside the learner's, and Next
    // goes on. If it cannot be shown, the next Skip just skips.
    if (step.kind === 'core' && step.missed && step.session?.view.policy.hints && !step.revealTried) {
      step.revealTried = true
      await this.showSolution()
      if (step.session.view.solution_offered) await this.confirmSolution()
      this.#hold = Date.now() + HOLD_MS
      return
    }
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
    if (step.kind === 'core') {
      step.unchanged = false
      step.near = null
    } else step.code = null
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
    const run: Run = { id: newRequestId('g'), step, before: { phase: 'open', after: this.after, code: null } }
    this.#run = run
    step.grading = true
    await this.#follow(run, () =>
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
    step.near = null
    step.busy = true
    const first = session.view.attempts === 0 && step.tried.length === 0
    try {
      const out = await step.gate.run(key, (client_event) =>
        data.attempt((p) => p.attemptSubmit({ session_id: session.view.session_id, client_event, answer })),
      )
      if (!out) return
      const receipt = out.receipt
      if (receipt.correct === false) step.missed = step.scheduled = true
      if (!step.tried.some((x) => x.receipt.attempt_id === receipt.attempt_id)) step.tried.push({ receipt, answer })
      await this.#refresh(step)
      step.correct = receipt.correct
      const view = step.session!.view
      if (receipt.solved) {
        step.solved = true
        step.helped = receipt.hints_at_submission > 0
        // `attempts` of the fresh view also counts an answer whose reply was lost.
        step.independent = !step.helped && first && receipt.correct === true && view.attempts <= 1
        step.status = 'done'
      } else if (view.phase === 'done') step.status = 'done'
    } catch (e) {
      const why = notAsked(e)
      // Nothing was recorded, so an earlier verdict does not speak about what is in the field.
      if (why) {
        step.near = why
        step.correct = null
      } else step.error = problemText(e)
      await this.#refresh(step)
    } finally {
      step.busy = false
      this.#goOn()
    }
  }

  // ---------------------------------------------------------------- help (the ladder of session.ts)

  async requestHint(): Promise<void> {
    await this.#help((step, session_id) => this.#takeHint(step, session_id))
  }

  async #takeHint(step: CoreStep, session_id: string): Promise<void> {
    const client_event = (step.hintEvent ??= newEventId())
    try {
      await data.attempt((p) => p.hintRequest({ session_id, client_event }))
      step.hintEvent = null
    } catch (e) {
      // A refusal of the core is final for this event: only a failed delivery is repeated.
      if (!toPortError(e).retryable) step.hintEvent = null
      throw e
    }
  }

  async #offerForSolution(step: CoreStep, session_id: string): Promise<void> {
    const offer = async () => {
      step.session = await data.attempt((p) => p.solutionOffer({ session_id }))
    }
    const lower = () => {
      const next = step.session?.view.next_hint
      return next && next !== 'worked_example' ? next : null
    }
    try {
      await offer()
    } catch (e) {
      if (toPortError(e).retryable || !lower()) throw e
      for (let level = lower(); level; level = lower()) {
        await this.#takeHint(step, session_id)
        await this.#refresh(step)
        if (lower() === level) throw e
      }
      await offer()
    }
  }

  async #confirmOffered(step: CoreStep, session_id: string): Promise<void> {
    const client_event = (step.solutionEvent ??= newEventId())
    try {
      await data.attempt((p) => p.solutionConfirm({ session_id, client_event }))
      step.solutionEvent = null
    } catch (e) {
      if (!toPortError(e).retryable) step.solutionEvent = null
      throw e
    }
  }

  /**
   * "Show solution" as one action. The offer is asked for at once; a core that wants the earlier
   * hints shown first gets them taken (they are recorded and shown), then the offer again.
   * Nothing of the solution appears before `confirmSolution`.
   */
  async showSolution(): Promise<void> {
    await this.#help((step, session_id) => this.#offerForSolution(step, session_id))
  }

  /** "I don't know": offers (unless already offered) and confirms the solution in one click. */
  async dontKnow(): Promise<void> {
    const step = this.step
    const view = step?.kind === 'core' ? step.session?.view : null
    if (!view || !view.policy.hints || view.mode === 'exam' || view.mode === 'solo' || step?.kind !== 'core' || step.busy) return
    await this.#help(async (s, session_id) => {
      if (!s.session?.view.solution_offered) await this.#offerForSolution(s, session_id)
      if (s.session?.view.solution_offered) await this.#confirmOffered(s, session_id)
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
    await this.#help((step, session_id) => this.#confirmOffered(step, session_id))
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
    account(step)
    if (opened.view.outcome === 'solution_viewed') step.status = 'done'
  }
}

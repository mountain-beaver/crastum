// Practice: checks and exams are core assessment runs over one topic's pack, stored with the
// topic's thread (run_start, run_answer, run_finish). An open run survives leaving the screen
// and restarting the app: it is offered as Resume / Discard (D28). Results are the core's
// AssessmentResult; nothing here grades. Help of any kind is locked while a run is open.
import type { TopicId } from '../../lib/demo'
import type { AssessmentKind, AssessmentResult, ItemView, NotAskedDetail, RunStatus } from '../../lib/bridge/wire'
import { content } from '../../lib/bridge/content'
import { buildAnswer, draftFromText, draftToText, emptyDraft, type AnswerDraft } from '../../lib/data/answer'
import { data, packIdOf, threadIdOf } from '../../lib/data/app.svelte'
import { errorMessage, expressionMessage, notAsked } from '../../lib/data/errors'
import { emptyEvidence, evidenceOf, type EvidenceDraft } from '../../lib/data/evidence'
import { t } from '../../lib/i18n'
import { router } from '../../lib/router/router.svelte'
import { toast } from '../../lib/ui'
import { explorerScene } from '../lesson/session'
import { lessonThread, type LessonThread } from '../lesson/state.svelte'
import { planStore } from '../plan/plan.svelte'

export type PracticeKind = 'quick' | 'placement' | 'exam' | 'review' | 'transfer' | 'mixed'

const CORE: Record<PracticeKind, AssessmentKind> = {
  quick: 'quick_check',
  placement: 'placement',
  exam: 'exam',
  review: 'review',
  transfer: 'delayed_transfer',
  // A mixed check runs under exam rules (no help, nothing revealed until the end).
  mixed: 'exam',
}

/**
 * Mixed checks (stage 04) are stored with their own thread, `t-mixed` (topic `mixed`): the
 * discard record and the results live there, as a topic's live in the topic's thread.
 */
export const MIXED = 'mixed'
export type RunTopic = TopicId | typeof MIXED
/** Items taken from each topic in a mixed check. */
const MIXED_PER_PACK = 2

export function kindOf(core: AssessmentKind): PracticeKind {
  return (Object.keys(CORE) as PracticeKind[]).find((k) => CORE[k] === core) ?? 'quick'
}

/** A finished run as the Results tab lists it. */
export interface PracticeResult {
  id: string
  kind: PracticeKind
  topic: RunTopic
  /** Epoch milliseconds when the run was finished. */
  at: number
  result: AssessmentResult
}

export interface Attempt {
  runId: string
  kind: PracticeKind
  topic: RunTopic
  status: RunStatus
  /** What the learner entered for the current item (kept for Resume). */
  draft: AnswerDraft
  /** The explorer a scene item is answered in. */
  scene: LessonThread
  /** Reasoning and confidence for the current item (D-62); never shown a verdict until the end. */
  evidence: EvidenceDraft
  /** Why the last answer was not taken. */
  error: string | null
  /** The last typed answer was close and not taken; gone on the next edit. */
  near?: NotAskedDetail['why'] | null
  busy: boolean
}

export interface StartRequest {
  kind: PracticeKind
  topic?: TopicId
}

export type PracticeView = 'overview' | 'exam' | 'recap'

/** Share of correct answers that counts a topic as passed in a placement check. */
export const PASS_SHARE = 0.8

export function kindLabel(kind: PracticeKind): string {
  return t(`practice.kind.${kind}`)
}

/** Topics a placement result passed (by the core's score). */
export function passedTopics(result: PracticeResult): TopicId[] {
  const r = result.result
  return result.kind === 'placement' && result.topic !== MIXED && r.total > 0 && r.score / r.total >= PASS_SHARE ? [result.topic] : []
}

const topicOfThread = (id: string | null): RunTopic | null => {
  if (id === threadIdOf(MIXED)) return MIXED
  const tp = id?.startsWith('t-') ? content.topic(id.slice(2)) : undefined
  return tp?.id ?? null
}

/** The built-in topic of a pack id (`atlas.<topic>`), if any. */
export function topicOfPack(pack: string | null | undefined): TopicId | null {
  return pack?.startsWith('atlas.') ? (content.topic(pack.slice(6))?.id ?? null) : null
}

/** The topic an item belongs to: the run's, or for a mixed check the item's own pack. */
export function itemTopic(topic: RunTopic, item: { source?: { pack: string } | null } | null | undefined): TopicId | null {
  return topic === MIXED ? topicOfPack(item?.source?.pack) : topic
}

/** The plan's built-in topics that have a pack: what a mixed check draws from. */
export function mixedTopics(): TopicId[] {
  return runTopics().filter((tp) => !!data.pack(tp))
}

/**
 * The plan's topics a run can draw from. Runs are of topics, not of lessons: a goal made of lessons
 * leaves the checks with the topics of the first goal, as before it.
 */
function runTopics(): TopicId[] {
  const own = planStore.order.filter((id): id is TopicId => !!content.topic(id))
  if (own.length || !planStore.order.length) return own
  return content.planTracks()['Math for robotics'].filter((id): id is TopicId => !!content.topic(id))
}

class PracticeStore {
  results: PracticeResult[] = $derived(
    data.results.map((r) => ({
      id: r.run.run_id,
      kind: r.topic === MIXED ? 'mixed' : kindOf(r.run.kind),
      topic: r.topic as RunTopic,
      at: r.result.finished_utc,
      result: r.result,
    })),
  )
  /** The run in progress or paused; null when none. */
  attempt: Attempt | null = $state(null)
  view: PracticeView = $state('overview')
  recapId: string | null = $state(null)
  /** A start that waits for a decision because a paused run exists. */
  pending: StartRequest | null = $state(null)
  /** Text for the always-mounted live region (E8). */
  announcement = $state('')
  /** The control that should take focus once the overview shows again. */
  focusTarget: 'resume' | 'heading' | 'tab' | null = $state(null)
  starting = $state(false)
  #pendingTimer: ReturnType<typeof setTimeout> | undefined

  recap: PracticeResult | null = $derived(this.results.find((r) => r.id === this.recapId) ?? null)

  /** Offers the newest open run the learner has not discarded (after a restart or a restore). */
  sync() {
    const keep = this.attempt && data.openRuns.some((r) => r.run_id === this.attempt?.runId)
    if (keep) return
    const discarded = (r: RunStatus) => !!r.thread_id && (data.viewOf(r.thread_id).discarded ?? []).includes(r.run_id)
    const open = data.openRuns.find((r) => !r.finished && !discarded(r) && topicOfThread(r.thread_id))
    this.attempt = open ? this.#attemptOf(open) : null
    if (!this.attempt && this.view === 'exam') this.view = 'overview'
  }

  #attemptOf(status: RunStatus): Attempt {
    const topic = topicOfThread(status.thread_id) as RunTopic
    const item = status.current
    return {
      runId: status.run_id,
      kind: topic === MIXED ? 'mixed' : kindOf(status.kind),
      topic,
      status,
      draft: item ? draftFromText(item.input, item.pending) : emptyDraft({ kind: 'integer' }),
      scene: lessonThread(`exam-${status.run_id}-${status.cursor}`, content.topic(itemTopic(topic, item)) ?? null),
      evidence: emptyEvidence(),
      error: null,
      busy: false,
    }
  }

  /**
   * Starts a run, or asks first when a paused one would be set aside. False when nothing can
   * start (a plan without topics): the learner is told why and the caller stays where it is.
   */
  request(req: StartRequest): boolean {
    if (req.kind === 'mixed' ? mixedTopics().length < 2 : !this.#topicFor(req)) {
      toast.show(t(req.kind === 'mixed' ? 'practice.mixed.noTopics' : 'practice.noTopics'), { tone: 'alert' })
      return false
    }
    if (this.attempt) this.pending = req
    else void this.#start(req)
    return true
  }

  /** Sets the paused run aside (it stays recorded) and starts the pending one. */
  async confirmPending() {
    const req = this.pending
    this.pending = null
    if (!req) return
    if (this.attempt && !(await this.#discard(this.attempt))) return
    await this.#start(req)
  }

  cancelPending() {
    this.pending = null
  }

  /** The topic a start is about: the one asked for, else the plan's current week, else its first. */
  #topicFor({ topic }: StartRequest): TopicId | null {
    const current = content.topic(planStore.current?.topic ?? null)?.id
    return topic ?? current ?? runTopics()[0] ?? null
  }

  async #start(req: StartRequest): Promise<boolean> {
    if (req.kind === 'mixed') return this.#startMixed()
    const topic = content.topic(this.#topicFor(req))
    const pack = data.pack(topic?.id)
    if (!topic || !pack || this.starting) return false
    this.starting = true
    try {
      const status = await data.call(async (port) => {
        await data.topicThread(topic.id, topic.title, topic.subject)
        return port.runStart({
          run_id: `r-${topic.id}-${Date.now().toString(36)}`,
          thread_id: threadIdOf(topic.id),
          kind: CORE[req.kind],
          pack_id: packIdOf(topic.id),
          pack_rev: pack.rev,
        })
      })
      return this.#opened(status)
    } finally {
      this.starting = false
    }
  }

  /** A mixed check over the plan's topics (the core picks and interleaves the items). */
  async #startMixed(): Promise<boolean> {
    const topics = mixedTopics()
    if (topics.length < 2 || this.starting) return false
    this.starting = true
    try {
      const status = await data.call(async (port) => {
        await data.topicThread(MIXED, t('practice.kind.mixed'), 'math')
        return port.mixedCheckStart({
          run_id: `r-${MIXED}-${Date.now().toString(36)}`,
          thread_id: threadIdOf(MIXED),
          kind: CORE.mixed,
          packs: topics.map((tp) => ({ pack_id: packIdOf(tp), pack_rev: data.pack(tp)?.rev ?? 1 })),
          per_pack: MIXED_PER_PACK,
        })
      })
      return this.#opened(status)
    } finally {
      this.starting = false
    }
  }

  #opened(status: RunStatus | null): boolean {
    if (!status) return false
    data.openRuns = [status, ...data.openRuns.filter((r) => r.run_id !== status.run_id)]
    this.attempt = this.#attemptOf(status)
    this.view = 'exam'
    // A fresh run silences the last message, so an identical one is announced again.
    this.announcement = ''
    // Leaving the exam in any way returns to Training, where the paused run is offered.
    router.setTab('training')
    return true
  }

  /** Leaves the exam view but keeps the run (D27, D28). */
  exit() {
    if (this.view !== 'exam') return
    this.#savePending(true)
    this.focusTarget = 'resume'
    this.view = 'overview'
    router.setTab('training')
  }

  async resume() {
    const a = this.attempt
    if (!a) return
    this.view = 'exam'
    // Answered to the end before a restart, not yet scored: finish it now (the exam view shows
    // that it is scoring, and the error with a retry if that fails).
    if (!a.status.current) await this.finish()
  }

  /** Scores a run whose every item is answered; a failure stays on screen with a retry. */
  async finish() {
    const a = this.attempt
    if (!a || a.busy || a.status.current) return
    a.busy = true
    a.error = null
    try {
      await this.#finish(a)
    } catch (e) {
      a.error = errorMessage(e).body
    } finally {
      a.busy = false
    }
  }

  async discard() {
    const a = this.attempt
    if (!a || !(await this.#discard(a))) return
    this.view = 'overview'
    this.announcement = t('practice.announce.discarded')
  }

  /** Records the discard with the topic's thread; the run itself stays in the store. */
  async #discard(a: Attempt): Promise<boolean> {
    const id = threadIdOf(a.topic)
    const view = data.viewOf(id)
    const saved = await data.call(() => data.saveThreadState(id, { view: { ...view, discarded: [...(view.discarded ?? []), a.runId] } }))
    if (!saved) return false
    data.openRuns = data.openRuns.filter((r) => r.run_id !== a.runId)
    if (this.attempt?.runId === a.runId) this.attempt = null
    return true
  }

  /** The learner typed or chose something: kept with the run a moment later (Resume restores it). */
  edited() {
    const a = this.attempt
    if (!a) return
    a.error = null
    a.near = null
    this.#savePending(false)
  }

  #savePending(now: boolean) {
    const a = this.attempt
    if (!a) return
    clearTimeout(this.#pendingTimer)
    const send = () => {
      const text = draftToText(a.draft)
      if (text === a.status.current?.pending) return
      void data.call((p) => p.runPendingSave({ run_id: a.runId, text }), { quiet: true }).then((st) => {
        if (st && this.attempt?.runId === a.runId) a.status = st
      })
    }
    if (now) send()
    else this.#pendingTimer = setTimeout(send, 500)
  }

  /** Sends the answer of the current item once; the last answer finishes the run. */
  async answer() {
    const a = this.attempt
    const item: ItemView | null | undefined = a?.status.current
    if (!a || !item || a.busy) return
    const built = buildAnswer(item.input, a.draft, explorerScene(a.scene))
    if (!built.ok) {
      a.error = t(built.error)
      return
    }
    clearTimeout(this.#pendingTimer)
    a.busy = true
    a.error = null
    a.near = null
    const before = a.status.cursor
    try {
      let status: RunStatus
      try {
        status = await data.attempt((p) => p.runAnswer({ run_id: a.runId, answer: built.answer, evidence: evidenceOf(a.evidence) }))
      } catch (e) {
        // The answer may have been recorded before the reply was lost: never send it twice.
        const now = await data.call((p) => p.runStatus({ run_id: a.runId }), { quiet: true })
        if (!now || now.cursor <= before) throw e
        status = now
      }
      a.status = status
      a.evidence = emptyEvidence()
      data.openRuns = data.openRuns.map((r) => (r.run_id === a.runId ? status : r))
      // Every item answered: the run is finished and scored now (the core sets `finished` then).
      // The exam view shows "scoring" meanwhile, and a failure with a retry (finish()).
      if (status.finished || !status.current) await this.#finish(a)
      else {
        a.draft = status.current ? draftFromText(status.current.input, status.current.pending) : a.draft
        a.scene = lessonThread(`exam-${a.runId}-${status.cursor}`, content.topic(itemTopic(a.topic, status.current)) ?? null)
      }
    } catch (e) {
      const why = notAsked(e)
      if (why) a.near = why
      else a.error = expressionMessage(e) ?? errorMessage(e).body
    } finally {
      a.busy = false
    }
  }

  async #finish(a: Attempt) {
    const result = await data.attempt((p) => p.runFinish({ run_id: a.runId }))
    data.addResult({ run: a.status, topic: a.topic, result })
    void data.refresh(threadIdOf(a.topic)).catch(() => undefined)
    this.attempt = null
    this.recapId = a.runId
    this.view = 'recap'
    this.announcement = t('practice.announce.finished', { name: kindLabel(a.kind), score: result.score, total: result.total })
  }

  openRecap(id: string) {
    if (!this.results.some((r) => r.id === id)) return
    this.recapId = id
    this.view = 'recap'
  }

  closeRecap() {
    this.view = 'overview'
    this.focusTarget = 'tab'
    router.setTab('results')
  }
}

export const practice = new PracticeStore()

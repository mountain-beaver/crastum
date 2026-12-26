// The learner's plan: goal, days and session length and the placement order are the active
// revision of a core plan book in the store (plan_propose, plan_apply, plan_undo); this file
// maps it to what the plan screen shows and holds the sheet that edits it.
import { content } from '../../lib/bridge/content'
import type { PlanId, PlanWeek, TopicEvidence, TopicId } from '../../lib/demo'
import type { ContentPort } from '../../lib/bridge/port'
import type { PlanBook, PlanContent, PlanNode, StudyConstraints } from '../../lib/bridge/wire'
import { data } from '../../lib/data/app.svelte'
import { demoStorage } from '../../lib/demo/storage'
import { tick } from 'svelte'
import { inLanguage, t } from '../../lib/i18n'
import { isLesson, LESSON_IDS, lessonOf } from '../../lib/lessons/registry'
import { router } from '../../lib/router/router.svelte'
import { toast } from '../../lib/ui'
import { lessonRequest } from '../lesson/state.svelte'
import { closestTopics } from '../start/match'

export interface PlanSettings {
  /** What the learner wants, in their own words (any text). */
  goal: string
  /** Built-in track the weeks come from: the goal itself when it is a built-in one, else ''. */
  track: string
  /** Built-in topics kept as a starting point for a goal of the learner's own; empty for a built-in goal. */
  topics: PlanId[]
  days: number
  minutes: number
}

export const DAY_OPTIONS = [2, 3, 4, 5, 6, 7]
export const MINUTE_OPTIONS = [15, 30, 45, 60]

/** Share of the weekly time planned for study; the rest stays free. */
const STUDY_SHARE = 0.85

export interface Budget {
  total: number
  study: number
  free: number
}

export function budget(days: number, minutes: number): Budget {
  const total = days * minutes
  const study = Math.floor(total * STUDY_SHARE)
  return { total, study, free: total - study }
}

/** Goal text without stray spaces. */
export function normalizeGoal(text: string): string {
  return text.trim().replace(/\s+/g, ' ')
}

export type GoalMatch =
  | { kind: 'known'; goal: string }
  | { kind: 'new'; goal: string; closest: TopicId[] }

/** How many related built-in topics a new goal offers at most. */
const CLOSEST = 3

// A built-in goal is stored under its English name; on screen it has the name of the language.
const GOAL_NAMES = {
  'How a neural network learns': 'plan.goalName.neural',
  'Calculus from the start': 'plan.goalName.calculus',
  Algorithms: 'plan.goalName.algorithmsOnly',
  'Math for robotics': 'plan.goalName.robotics',
  'Physics and electronics': 'plan.goalName.electronics',
  'Algorithms and growth': 'plan.goalName.algorithms',
} as const

/** The goal as the learner reads it: their own words stay as they are. */
export const goalLabel = (goal: string): string => (Object.hasOwn(GOAL_NAMES, goal) ? t(GOAL_NAMES[goal as keyof typeof GOAL_NAMES]) : goal)

/**
 * Maps a typed goal onto the built-in tracks. A goal that names one, in English or as shown (any
 * letter case), is known.
 * Anything else is a goal of the learner's own: no plan exists for it, and the built-in topics
 * whose words appear in the goal (the matcher of the start screen) are offered as a starting
 * point, none when nothing matches.
 */
export function matchGoal(text: string): GoalMatch {
  const goal = normalizeGoal(text)
  const known = Object.keys(content.planTracks()).find((name) => [name, goalLabel(name)].some((n) => n.toLowerCase() === goal.toLowerCase()))
  if (known) return { kind: 'known', goal: known }
  return { kind: 'new', goal, closest: closestTopics(content.topics(), goal, CLOSEST).map((tp) => tp.id) }
}

/** Topics of a built-in track (or, for a goal of the learner's own, its kept topics) in learning order; topics passed in a placement check move to the end. */
export function orderFor(trackName: string, passed: readonly PlanId[] | null, topics: readonly PlanId[] = []): PlanId[] {
  const track = trackName ? [...(content.planTracks()[trackName] ?? [])] : [...topics]
  if (!passed) return track
  return track.sort((a, b) => Number(passed.includes(a)) - Number(passed.includes(b)))
}

/** A topic is done when it has steps and all are finished; one without steps is never done by default. */
export function topicDone(ev: TopicEvidence): boolean {
  return ev.stepsTotal > 0 && ev.stepsDone >= ev.stepsTotal
}

/**
 * Evidence of a plan topic as every screen shows it: tasks solved by the core's receipts. The
 * lesson footer, Today, Curriculum and Progress all read this one source, so their counts agree.
 */
export function evidenceOf(topic: PlanId): TopicEvidence {
  return content.topicEvidence(topic)
}

/** Weeks of a path: finished topics are done, the first unfinished one is current, then next, then locked. */
export function buildWeeks(order: readonly PlanId[]): PlanWeek[] {
  const steps = content.planSteps()
  let current = false
  let next = false
  return order.map((topic, i) => {
    const ev = evidenceOf(topic)
    const share = ev.stepsTotal ? ev.stepsDone / ev.stepsTotal : 0
    let state: PlanWeek['state']
    if (topicDone(ev)) {
      state = 'done'
    } else if (!current) {
      state = 'current'
      current = true
    } else if (!next || share > 0) {
      // A topic the learner has already started is never locked, wherever the path puts it.
      state = 'next'
      next = true
    } else {
      state = 'locked'
    }
    return { week: i + 1, topic, step: steps.length ? steps[i % steps.length] : '', state, progress: share > 0 ? share : undefined }
  })
}

/** The starting goal before D-127: who worked in its topics and in no lesson keeps it. */
const FIRST_GOAL = 'Math for robotics'

/** Where the starting goal is kept until the learner chooses one. */
const START_KEY = 'startGoal'

const tried = (id: PlanId) => content.topicEvidence(id).attempts > 0

/** Decided once: later answers in a lesson or a topic must not swap the plan (`keepStartGoal`). */
function startGoal(): string {
  const { goal } = content.plan()
  const topics = content.planTracks()[FIRST_GOAL].some(tried)
  const lessons = LESSON_IDS.some(tried)
  if (!topics && !lessons) return goal
  const kept = demoStorage.get(START_KEY)
  if (kept === goal || kept === FIRST_GOAL) return kept
  return topics && !lessons ? FIRST_GOAL : goal
}

/** Remembers the starting goal as soon as the learner's data is read, before the next answer. */
export function keepStartGoal() {
  if (data.status !== 'ready' || data.plan.active !== null) return
  // Without the packs nothing is known about what was tried.
  if (!content.planTracks()[FIRST_GOAL].every((id) => data.pack(id))) return
  const goal = startGoal()
  if (demoStorage.get(START_KEY) !== goal) demoStorage.set(START_KEY, goal)
}

function initial(): PlanSettings {
  const p = content.plan()
  const goal = startGoal()
  return { goal, track: goal, topics: [], days: p.daysPerWeek, minutes: p.minutesPerDay }
}

const isTopic = (id: string): id is TopicId => content.topics().some((tp) => tp.id === id)
/** A built-in step: a topic or a lesson. */
const isStep = (id: string): id is PlanId => isTopic(id) || isLesson(id)
/** Minutes a step takes: a lesson says its own. */
export const minutesOf = (id: PlanId) => (isLesson(id) ? lessonOf(id).minutes : TOPIC_MINUTES)
/** Node of a goal of the learner's own that has no built-in topics yet (a core plan needs one node). */
const GOAL_NODE = 'own-goal'
/** Minutes a topic's lesson and practice take, for the core's schedule. */
export const TOPIC_MINUTES = 60

/** The learner's plan settings as the active revision of the core plan book holds them. */
export function settingsOf(c: PlanContent | null): { settings: PlanSettings; passed: PlanId[] | null } {
  if (!c) return { settings: initial(), passed: null }
  // A goal of the learner's own can have the name of a built-in one: its steps tell them apart.
  const known = Object.entries(content.planTracks()).find(
    ([name, track]) => name === c.goal && c.nodes.every((n) => (track as readonly string[]).includes(n.id)),
  )?.[0]
  const topics = c.nodes.map((n) => n.id).filter(isStep)
  const placed = c.placed.filter(isStep)
  return {
    settings: {
      goal: c.goal,
      track: known ?? '',
      topics: known ? [] : topics,
      days: c.constraints.days_per_week,
      minutes: c.constraints.minutes_per_session,
    },
    passed: placed.length ? placed : null,
  }
}

/**
 * Plan settings as a core plan: one node per topic in learning order. A node requires the
 * topics it builds on that come earlier in the plan (the plan graph's links; never a cycle
 * and never a change of order).
 */
export function planRequest(s: PlanSettings): { goal: string; constraints: StudyConstraints; nodes: PlanNode[] } {
  const ids: string[] = [...(s.track ? (content.planTracks()[s.track] ?? []) : s.topics)]
  const before = (id: string) => ids.slice(0, ids.indexOf(id))
  const nodes: PlanNode[] = ids.length
    ? ids.map((id) => ({
        id,
        title: isLesson(id) ? inLanguage(lessonOf(id).title) : (content.topic(id)?.title ?? id),
        requires: content.topicRequires(id).filter((r) => before(id).includes(r)),
        minutes: minutesOf(id as PlanId),
      }))
    : [{ id: GOAL_NODE, title: s.goal, requires: [], minutes: TOPIC_MINUTES }]
  return {
    goal: s.goal,
    constraints: { days_per_week: s.days, minutes_per_session: s.minutes, weeks: Math.min(12, Math.max(1, nodes.length)) },
    nodes,
  }
}

function activeContent(book: PlanBook): PlanContent | null {
  return book.revisions.find((r) => r.rev === book.active)?.content ?? null
}

class PlanStore {
  /** The active revision of the learner's plan book (or the starting plan before any change). */
  readonly #active = $derived(settingsOf(activeContent(data.plan)))
  readonly settings: PlanSettings = $derived(this.#active.settings)
  /** Topics passed in the last applied placement check, or null for the standard order. */
  readonly passed: PlanId[] | null = $derived(this.#active.passed)
  /** The revision Undo returns to, or null when there is nothing to undo. */
  readonly previous: number | null = $derived(data.plan.revisions.find((r) => r.rev === data.plan.active)?.parent ?? null)
  /** Which sheet is open. The placement sheet shows `placementDraft`. */
  sheet: 'edit' | 'placement' | null = $state(null)
  placementDraft: PlanId[] = $state([])
  /** A change is on its way to the store. */
  busy = $state(false)

  order = $derived(orderFor(this.settings.track, this.passed, this.settings.topics))
  weeks = $derived(buildWeeks(this.order))
  /** The week to work on now; the first week when every topic is done; undefined for an empty path. */
  current: PlanWeek | undefined = $derived(this.weeks.find((w) => w.state === 'current') ?? this.weeks[0])
  /** The goal is one of the learner's own: its weeks, if any, are only built-in starting topics, not a plan for it. */
  startingPoint = $derived(this.settings.track !== this.settings.goal)
  budget = $derived(budget(this.settings.days, this.settings.minutes))

  /** Weeks of the current plan as a placement check with `passed` would order them. */
  placementWeeks(passed: readonly PlanId[]): PlanWeek[] {
    return buildWeeks(orderFor(this.settings.track, passed, this.settings.topics))
  }

  /** The starting plan becomes revision 1 before the first change, so Undo can return to it. */
  async #base(port: ContentPort) {
    if (data.plan.active !== null) return
    await port.planPropose(planRequest(this.settings))
    await port.planApply({})
  }

  /** The change in progress (a plan change or an undo), for those who must wait for it. */
  #running: Promise<unknown> = Promise.resolve()

  #change(f: (port: ContentPort) => Promise<unknown>): Promise<boolean> {
    if (this.busy) return Promise.resolve(false)
    const run = this.#changeNow(f)
    this.#running = run.catch(() => undefined)
    return run
  }

  async #changeNow(f: (port: ContentPort) => Promise<unknown>): Promise<boolean> {
    this.busy = true
    try {
      const book = await data.call(async (port) => {
        await this.#base(port)
        await f(port)
        return port.planGet()
      })
      if (!book) {
        // A part may have been applied (the starting plan): show what the store holds.
        const now = await data.call((p) => p.planGet(), { quiet: true })
        if (now) data.setPlan(now)
        return false
      }
      data.setPlan(book)
      return true
    } finally {
      this.busy = false
    }
  }

  /** Makes sure the plan is stored (the starting plan becomes revision 1): the plan graph needs it. */
  async ensureStored(): Promise<boolean> {
    // A change in progress (the learner applied settings as the graph opened) stores the plan
    // itself: wait for it instead of reporting a failure.
    while (this.busy) await this.#running
    if (data.plan.active !== null) return true
    return this.#change(async () => undefined)
  }

  /** Applies edited settings as a new revision. The placement order resets, history stays. */
  apply(draft: PlanSettings): Promise<boolean> {
    return this.#change(async (port) => {
      await port.planPropose(planRequest(draft))
      await port.planApply({})
    })
  }

  /** Applies the placement order after a placement check. No passed topic: nothing changes. */
  applyPlacement(passed: readonly PlanId[]): Promise<boolean> {
    if (!passed.length) return Promise.resolve(false)
    return this.#change(async (port) => {
      await port.planProposePlacement({ passed: [...passed] })
      await port.planApply({})
    })
  }

  /** Returns to the previous revision (core `undo`). */
  undo(): Promise<boolean> {
    if (this.previous === null || this.busy) return Promise.resolve(false)
    const run = this.#undoNow()
    this.#running = run.catch(() => undefined)
    return run
  }

  async #undoNow(): Promise<boolean> {
    this.busy = true
    try {
      const book = await data.call(async (port) => {
        await port.planUndo()
        return port.planGet()
      })
      if (book) data.setPlan(book)
      return !!book
    } finally {
      this.busy = false
    }
  }

  openPlacement(passed: readonly PlanId[]) {
    this.placementDraft = [...passed]
    this.sheet = 'placement'
  }
}

export const planStore = new PlanStore()

/** Opens the lesson thread of a topic; `notes` opens its Notes sheet there (Reflection). */
export function openLesson(topic: PlanId, opts: { notes?: boolean } = {}) {
  if (isLesson(topic)) return router.go('course', topic)
  const thread = content.threads().find((x) => x.topic === topic)
  if (!thread) return
  if (opts.notes) lessonRequest.notesFor = thread.id
  router.openThread(thread.id)
}

/** Controls of the plan screen that outlive a change, for focus after Undo (E8). */
export const planUi: { editButton: HTMLElement | undefined } = { editButton: undefined }

/** Undoes the last plan change and says so. Focus moves to Edit plan: the Undo control that was used is gone. */
export async function undoPlan() {
  if (planStore.previous === null) return
  if (!(await planStore.undo())) return
  toast.show(t('plan.toast.undone'))
  await tick()
  planUi.editButton?.focus()
}

function announceChange(text: string) {
  toast.show(text, { action: { label: t('action.undo'), run: undoPlan } })
}

/** Applies edited settings and offers Undo in a toast. */
export async function applyPlan(draft: PlanSettings) {
  if (await planStore.apply(draft)) announceChange(t('plan.toast.applied'))
}

/** Applies the placement order and offers Undo in a toast. A check with no passed topic changes nothing. */
export function applyPlacementOrder(passed: readonly PlanId[]): boolean {
  if (!passed.length) return false
  void planStore.applyPlacement(passed).then((ok) => ok && announceChange(t('plan.toast.placement')))
  return true
}

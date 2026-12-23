// What the Plan & Map screen shows across topics: the maps of the plan's topics, the next step
// inside the current one, how many weeks are left at the learner's pace, and the past answers of
// a task. Every fact comes from the core's maps and receipts; only the forecast is arithmetic.
import type { KnowledgeMap, MapNode, Receipt } from '../../lib/bridge/wire'
import type { TopicId } from '../../lib/demo'
import { data, packIdOf } from '../../lib/data/app.svelte'
import { errorMessage } from '../../lib/data/errors'
import { spoken, type Say } from '../../lib/i18n'
import { lessonThread } from '../lesson/state.svelte'
import { content } from '../../lib/bridge/content'
import { taskOfSession } from '../../lib/data/ids'
import { TOPIC_MINUTES, evidenceOf, planStore, topicDone, type Budget } from './plan.svelte'

/** A topic of the plan on the calendar: the weeks its remaining study falls into, 1 being this week. */
export interface RouteStop {
  topic: TopicId
  done: boolean
  /** null for a finished topic. */
  from: number | null
  to: number | null
}

/**
 * The plan at the learner's pace. A topic takes TOPIC_MINUTES, less the share of its tasks already
 * solved; the topics follow one another and fill the study time of each week. An estimate, never
 * a deadline: it is computed again from what is left each time.
 */
export function forecast(order: readonly TopicId[], pace: Budget, share: (t: TopicId) => number = shareDone): { weeks: number; stops: RouteStop[] } {
  let used = 0
  const stops = order.map((topic): RouteStop => {
    const left = TOPIC_MINUTES * (1 - Math.min(1, Math.max(0, share(topic))))
    if (left <= 0 || pace.study <= 0) return { topic, done: left <= 0, from: null, to: null }
    const from = Math.floor(used / pace.study) + 1
    used += left
    return { topic, done: false, from, to: Math.ceil(used / pace.study) }
  })
  return { weeks: pace.study > 0 ? Math.ceil(used / pace.study) : 0, stops }
}

function shareDone(topic: TopicId): number {
  const ev = evidenceOf(topic)
  return ev.stepsTotal > 0 ? ev.stepsDone / ev.stepsTotal : 0
}

/** The task that continues the plan: the open one of the current topic, else its first unsolved one. */
export function nextStep(): { topic: TopicId; task: string; title: string } | null {
  const topic = planStore.current?.topic
  if (!topic || topicDone(evidenceOf(topic))) return null
  const pack = data.pack(topic)
  if (!pack) return null
  const solved = data.solvedTasks(topic)
  const open = data.details[content.threads().find((th) => th.topic === topic)?.id ?? '']?.session?.view.task
  const task = pack.tasks.find((x) => x.id === open && !solved.has(x.id)) ?? pack.tasks.find((x) => !solved.has(x.id))
  return task ? { topic, task: task.id, title: task.title } : null
}

/** One past answer to a task in its lesson. */
export interface PastAnswer {
  id: string
  at: number
  correct: boolean | null
  hints: number
  /** What went wrong, when the core recognised the mistake. */
  repair: string | null
  /** The answer itself, known only for answers given in this window: the store keeps the verdict, not the value. */
  given: NonNullable<ReturnType<typeof lessonThread>['last']>['answer']
}

/** Past answers to a task, newest first. */
export function pastAnswers(topic: string, task: string): PastAnswer[] {
  const thread = content.threads().find((th) => th.topic === topic)
  const tried = thread ? lessonThread(thread.id, content.topic(topic) ?? null).tried : []
  const given = (r: Receipt) => tried.find((x) => x.receipt.attempt_id === r.attempt_id)?.answer ?? null
  return data
    .receipts(topic)
    .filter((r) => taskOfSession(r.receipt.session_id) === task)
    .map(({ receipt: r, at }) => ({ id: r.attempt_id, at, correct: r.correct, hints: r.hints_at_submission, repair: r.misconception?.repair ?? null, given: given(r) }))
    .sort((a, b) => b.at - a.at)
}

/** Titles of the tasks a task builds on. */
export function buildsOn(map: KnowledgeMap, task: string): MapNode[] {
  const from = new Set(map.links.filter((l) => l.to === task).map((l) => l.from))
  return map.nodes.filter((n) => from.has(n.id))
}

/** The maps of all built-in topics, for the squares of the canvas and the route. */
class TopicMaps {
  maps: Readonly<Record<string, KnowledgeMap>> = $state.raw({})
  loading = $state(false)
  #error: Say | null = $state.raw(null)
  #seq = 0

  get error(): string | null {
    return spoken(this.#error)
  }

  /** Reads every map; a topic whose map is refused is missing, the others still show. */
  async load() {
    const my = ++this.#seq
    this.loading = true
    this.#error = null
    const read = await Promise.all(
      content.topics().map(async (tp) => {
        const pack = data.pack(tp.id)
        if (!pack) return null
        try {
          return [tp.id, await data.attempt((p) => p.knowledgeMap({ pack_id: packIdOf(tp.id), pack_rev: pack.rev }))] as const
        } catch (e) {
          if (my === this.#seq) this.#error = () => errorMessage(e).body
          return null
        }
      }),
    )
    if (my !== this.#seq) return
    this.maps = Object.fromEntries(read.filter((x) => x !== null))
    this.loading = false
  }

  reset() {
    this.#seq++
    this.maps = {}
    this.#error = null
    this.loading = false
  }
}

export const topicMaps = new TopicMaps()

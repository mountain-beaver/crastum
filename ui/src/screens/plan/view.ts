// What the map and the route say about a topic: its short state, its place in the weeks and how a
// past answer reads. The facts come from the plan stores; nothing here grades.
import { content } from '../../lib/bridge/content'
import type { Answer, InputSpec, KnowledgeMap, MapNode } from '../../lib/bridge/wire'
import type { TopicEvidence, TopicId } from '../../lib/demo'
import { describeAnswer, type SceneContext } from '../../lib/data/answer'
import { t } from '../../lib/i18n'
import { categoryName } from './map.svelte'
import { topicMaps, type RouteStop } from './overview.svelte'
import { evidenceOf, planStore, topicDone } from './plan.svelte'

export type TopicStatus =
  | { kind: 'done' }
  | { kind: 'progress'; done: number; total: number }
  | { kind: 'started' }
  | { kind: 'after'; topic: TopicId }
  | { kind: 'new' }

export function topicStatus(ev: TopicEvidence, requires: readonly TopicId[], done: (id: TopicId) => boolean): TopicStatus {
  if (topicDone(ev)) return { kind: 'done' }
  if (ev.stepsDone > 0) return { kind: 'progress', done: ev.stepsDone, total: ev.stepsTotal }
  if (ev.attempts > 0) return { kind: 'started' }
  const waiting = requires.find((id) => !done(id))
  return waiting ? { kind: 'after', topic: waiting } : { kind: 'new' }
}

export const topicTitle = (id: string) => content.topic(id)?.title ?? id

export function statusText(s: TopicStatus): string {
  switch (s.kind) {
    case 'done':
      return t('plan.topic.done')
    case 'progress':
      return t('plan.topic.progress', { done: s.done, total: s.total })
    case 'started':
      return t('plan.topic.started')
    case 'after':
      return t('plan.topic.after', { topic: topicTitle(s.topic) })
    case 'new':
      return t('plan.topic.new')
  }
}

export interface TopicCard {
  id: TopicId
  title: string
  inPlan: boolean
  /** Position in the plan, from 1; 0 outside it. */
  position: number
  requires: readonly TopicId[]
  status: TopicStatus
  /** Tasks in the order the core lays them out; empty while the map is not read. */
  tasks: MapNode[]
}

export const inOrder = (map: KnowledgeMap | undefined): MapNode[] => [...(map?.nodes ?? [])].sort((a, b) => a.layer - b.layer || a.order - b.order)

/** Every built-in topic: the plan's in plan order, then the others. */
export function topicCards(): TopicCard[] {
  const plan = planStore.order
  const others = content.topics().map((tp) => tp.id).filter((id): id is TopicId => !plan.includes(id as TopicId))
  return [...plan, ...others].map((id) => {
    const requires = content.topicRequires(id)
    return {
      id,
      title: topicTitle(id),
      inPlan: plan.includes(id),
      position: plan.indexOf(id) + 1,
      requires,
      status: topicStatus(evidenceOf(id), requires, (r) => topicDone(evidenceOf(r))),
      tasks: inOrder(topicMaps.maps[id]),
    }
  })
}

/** The accessible name and tooltip of one task's square. */
export function taskName(n: MapNode): string {
  const facts = { title: n.title, category: categoryName(n.category) }
  return t(n.weak ? 'plan.task.nameWeak' : n.corrected ? 'plan.task.nameCorrected' : 'plan.task.name', facts)
}

export interface WeekGroup {
  /** null: finished topics. */
  week: number | null
  stops: RouteStop[]
}

/** The route's sections: what is finished first, then the weeks topics start in. */
export function routeGroups(stops: readonly RouteStop[]): WeekGroup[] {
  const groups: WeekGroup[] = []
  const done = stops.filter((s) => s.done)
  if (done.length) groups.push({ week: null, stops: done })
  for (const stop of stops) {
    if (stop.done) continue
    const week = stop.from ?? 1
    const last = groups.at(-1)
    if (last && last.week === week) last.stops.push(stop)
    else groups.push({ week, stops: [stop] })
  }
  return groups
}

/** A past answer as the learner reads it: keys of options are never shown. */
export function answerText(given: Answer, input: InputSpec, scene: SceneContext): string {
  if (given.kind === 'composite' && input.kind === 'composite')
    return input.parts.filter((p) => p.name in given.parts).map((p) => answerText(given.parts[p.name], p.input, scene)).join(', ')
  return describeAnswer(given, input, scene)
}

// What the map and the route say about a topic: its short state, its place in the weeks and how a
// past answer reads. The facts come from the plan stores; nothing here grades.
import { content } from '../../lib/bridge/content'
import type { Answer, InputSpec, KnowledgeMap, MapNode } from '../../lib/bridge/wire'
import type { PlanId, TopicEvidence } from '../../lib/demo'
import { describeAnswer, type SceneContext } from '../../lib/data/answer'
import { topicTitle as knownName } from '../../lib/data/topic-title'
import { inLanguage, t } from '../../lib/i18n'
import { isLesson, lessonOf } from '../../lib/lessons/registry'
import { topicText } from '../lab/topic-text'
import { categoryName } from './map.svelte'
import { topicMaps, type RouteStop } from './overview.svelte'
import { evidenceOf, planStore, topicDone } from './plan.svelte'

export type TopicStatus =
  | { kind: 'done' }
  | { kind: 'progress'; done: number; total: number }
  | { kind: 'started' }
  | { kind: 'after'; topic: PlanId }
  | { kind: 'new' }

export function topicStatus(ev: TopicEvidence, requires: readonly PlanId[], done: (id: PlanId) => boolean): TopicStatus {
  if (topicDone(ev)) return { kind: 'done' }
  if (ev.stepsDone > 0) return { kind: 'progress', done: ev.stepsDone, total: ev.stepsTotal }
  if (ev.attempts > 0) return { kind: 'started' }
  const waiting = requires.find((id) => !done(id))
  return waiting ? { kind: 'after', topic: waiting } : { kind: 'new' }
}

/** A built-in topic as the sidebar names it: in the language on screen. */
export const topicTitle = (id: string) => (isLesson(id) ? inLanguage(lessonOf(id).title) : knownName(id, id))
/** What a step is about, in one line. */
export const topicAbout = (id: PlanId) => (isLesson(id) ? inLanguage(lessonOf(id).about) : topicText(id).description)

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
  id: PlanId
  title: string
  inPlan: boolean
  /** Position in the plan, from 1; 0 outside it. */
  position: number
  requires: readonly PlanId[]
  status: TopicStatus
  /** Tasks in the order the core lays them out; empty while the map is not read. */
  tasks: MapNode[]
}

export const inOrder = (map: KnowledgeMap | undefined): MapNode[] => [...(map?.nodes ?? [])].sort((a, b) => a.layer - b.layer || a.order - b.order)

/** Every built-in topic: the plan's in plan order, then the others. */
export function topicCards(): TopicCard[] {
  const plan = planStore.order
  const others = content.topics().map((tp) => tp.id as PlanId).filter((id) => !plan.includes(id))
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

/** At most `limit` topic names that directly require `id`, preserving `candidates` order (B5). */
export function opensNextTopics(
  id: PlanId | null,
  candidates: readonly PlanId[],
  requiresOf: (candidate: PlanId) => readonly PlanId[],
  titleOf: (candidate: PlanId) => string,
  limit = 3,
): string[] {
  if (!id || limit <= 0) return []
  const seen = new Set<PlanId>()
  const names: string[] = []
  for (const candidate of candidates) {
    if (candidate === id || seen.has(candidate)) continue
    seen.add(candidate)
    if (requiresOf(candidate).includes(id)) {
      names.push(titleOf(candidate))
      if (names.length >= limit) break
    }
  }
  return names
}

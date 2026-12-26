// What fits the learner next on the start screen: the same step the plan screen shows, the subject
// of a thread, and which topics of a subject are listed.
import { content } from '../../lib/bridge/content'
import { SUBJECTS, type Goal, type Subject } from '../../lib/bridge/places'
import { data } from '../../lib/data/app.svelte'
import type { TopicId } from '../../lib/demo'
import { CATALOGUE } from '../../lib/lessons/listing'
import { lessonOf, lessonOfThread } from '../../lib/lessons/registry'
import { displayGoal } from '../plan/goals'
import { isSolved } from './model'

/**
 * The next step as the plan screen names it: of the chosen goal of the learner, else of the built-in
 * plan `example` (null before anything was started). `computed`: skills give the states of a goal.
 */
export function planStep(goals: readonly Goal[], chosen: string, example: Goal | null, computed: boolean) {
  const saved = goals.find((g) => g.id === chosen)
  const goal = saved ? (computed ? saved : displayGoal(saved)) : example
  const step = goal?.steps.find((s) => s.state === 'next')
  return goal && step ? { goal, step, own: !!saved } : null
}

export function threadSubject(threadId: string): Subject {
  const lesson = lessonOfThread(threadId)
  if (lesson) return lessonOf(lesson).subject
  const topic = content.topic(content.thread(threadId)?.topic ?? null)
  if (topic && topic.subject !== 'mine') return CATALOGUE[topic.subject]
  const own = data.threadSummary(threadId)?.subject
  return SUBJECTS.find((s) => s === own) ?? 'other'
}

/** A list has room for `room`: the next step, then what is begun, then what is new. The order stays. */
export function fitting<T extends { id: string }>(cards: readonly T[], next: string | undefined, room = 4): readonly T[] {
  if (cards.length <= room) return cards
  const rank = ({ id }: T) => {
    if (id === next) return 0
    if (id === 'solids') return 3 // a model to play with, with no task
    const topic = id as TopicId
    if (isSolved(topic)) return 4
    return content.topicEvidence(topic).attempts > 0 ? 1 : 2
  }
  const best = new Set([...cards].sort((a, b) => rank(a) - rank(b)).slice(0, room))
  return cards.filter((c) => best.has(c))
}

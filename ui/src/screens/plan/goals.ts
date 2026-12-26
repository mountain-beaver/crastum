import type { Goal, GoalDraft, GoalStep, SkillRow } from '../../lib/bridge/places'
import { content } from '../../lib/bridge/content'
import { isLesson } from '../../lib/lessons/registry'
import { data, packIdOf, threadIdOf } from '../../lib/data/app.svelte'
import { demoStorage } from '../../lib/demo/storage'
import { t } from '../../lib/i18n'
import { topicText } from '../lab/topic-text'
import { goalLabel, minutesOf, planStore } from './plan.svelte'
import { route } from './route'
import { topicAbout, topicCards, type TopicCard } from './view'

type DraftSteps = GoalDraft['steps']

export function movable(steps: DraftSteps, index: number, delta: number) {
  const first = Math.min(index, index + delta)
  return Math.abs(delta) === 1 && first >= 0 && first + 1 < steps.length && !steps[first + 1].requires.includes(steps[first].id)
}

export function removeStep(steps: DraftSteps, index: number) {
  const removed = steps[index]
  return steps.filter(s => s !== removed).map(s => ({
    ...s, requires: [...new Set(s.requires.flatMap(id => id === removed.id ? removed.requires : [id]))],
  }))
}

export function links(goal: Goal, step: GoalStep) {
  return {
    before: goal.steps.filter(s => step.requires.includes(s.id)),
    after: goal.steps.filter(s => s.requires.includes(step.id)),
  }
}

export function picture(step: GoalStep, example: boolean) {
  return content.topics().find(tp => example ? tp.id === step.id :
    [tp.title, topicText(tp.id).title].some(title => title.toLowerCase() === step.title.trim().toLowerCase()))?.id
}

// The original plan book has no self-assessment field. Keep these marks separate from graded answers.
export function exampleMarks() {
  const marks = demoStorage.getJson<unknown>('planKnown')
  return Array.isArray(marks) ? marks.filter((v): v is string => typeof v === 'string') : []
}

/** The subject of a built-in goal that is not mathematics. */
const SUBJECT_OF: Readonly<Record<string, Goal['subject']>> = {
  'How a neural network learns': 'ai',
  Algorithms: 'computing',
  'Algorithms and growth': 'computing',
  'Physics and electronics': 'physics',
}

/**
 * The built-in plan as a goal. `skills` are the skills of the review, or null where nothing computes
 * them: only then are the states read from solved tasks and weak marks.
 */
export function exampleGoal(marks: string[], skills: readonly SkillRow[] | null): Goal {
  const { goal, minutes, track } = planStore.settings
  const cards = topicCards().filter(c => c.inPlan)
  const steps = cards.map((c): GoalStep => ({
    id: c.id, title: c.title, about: topicAbout(c.id), known: marks.includes(c.id), minutes: isLesson(c.id) ? minutesOf(c.id) : minutes,
    requires: c.requires.filter(id => planStore.order.indexOf(id) >= 0 && planStore.order.indexOf(id) < c.position - 1),
    thread_id: null, state: 'planned',
  }))
  const { states, reason } = skills ? fromSkills(steps, skills) : fromEvidence(steps, cards)
  return {
    id: '', name: goalLabel(goal), about: '', folder_id: null, created_utc: 0,
    steps: steps.map((s, i) => ({ ...s, state: states[i] })),
    subject: SUBJECT_OF[track] ?? 'mathematics',
    reason,
  }
}

function fromSkills(steps: GoalStep[], skills: readonly SkillRow[]) {
  return route(steps.map(s => {
    const own = skills.filter(k => k.pack_id === packIdOf(s.id))
    const solved = data.solvedTasks(s.id)
    const unfinished = data.pack(s.id)?.tasks.some(task => !solved.has(task.id) && !own.some(k => k.task_id === task.id))
    return { ...s, opened: own.length > 0 || data.threadSummary(threadIdOf(s.id)) !== undefined, skills: own, unfinished }
  }))
}

function fromEvidence(steps: GoalStep[], cards: TopicCard[]) {
  const states = cards.map((c, i): GoalStep['state'] =>
    steps[i].known || c.status.kind === 'done' ? 'settled' :
      c.tasks.some(n => n.weak) ? 'review' :
      c.status.kind === 'progress' || c.status.kind === 'started' ? 'learning' : 'planned')
  const i = states.findIndex(state => state !== 'settled')
  const gap = states[i] === 'review'
  if (i >= 0) states[i] = 'next'
  const reason: Goal['reason'] = i < 0 ? null : gap ? 'gap' : steps.some(s => s.requires.includes(steps[i].id)) ? 'prerequisite' : 'order'
  return { states, reason }
}

/** When a skill of the goal's steps comes back first; null when no step has one. Shown when nothing is next today. */
export function nextReview(goal: Goal, skills: readonly SkillRow[]): number | null {
  const of = goal.id
    ? new Set(goal.steps.flatMap(s => s.thread_id ?? []))
    : new Set(goal.steps.map(s => packIdOf(s.id)))
  const due = skills.filter(k => goal.id ? k.thread_id !== null && of.has(k.thread_id) : of.has(k.pack_id)).map(k => k.due_utc)
  return due.length ? due.reduce((a, b) => Math.min(a, b)) : null
}

export function question(step: GoalStep) {
  return t('plan.goal.ask', { title: step.title, about: step.about.trim() }).trim()
}

/** Older web cores only expose the stored marks and topic links. Never infer mastery from an opened topic. */
export function displayGoal(goal: Goal): Goal {
  if (goal.reason || !goal.steps.every(s => s.state === 'planned')) return goal
  const first = goal.steps.find(s => !s.known)
  return {
    ...goal,
    steps: goal.steps.map(s => ({
      ...s, state: s.known ? 'settled' : s === first ? 'next' : s.thread_id ? 'learning' : 'planned',
    })),
  }
}

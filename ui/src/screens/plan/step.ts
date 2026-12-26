// Where the goal goes on: the one answer the "Next" button of a lesson and the plan share.
import { data, packIdOf } from '../../lib/data/app.svelte'
import { places } from '../../lib/data/places.svelte'
import { demoStorage } from '../../lib/demo/storage'
import type { PlanId } from '../../lib/demo'
import { inLanguage } from '../../lib/i18n'
import { router } from '../../lib/router/router.svelte'
import { review } from '../practice/review.svelte'
import { isLesson, lessonOf } from '../../lib/lessons/registry'
import { topicTitle } from '../../lib/data/topic-title'
import { exampleMarks } from './goals'
import { openLesson, planStore } from './plan.svelte'

/** A step of a plan by its name on screen: a topic or a built-in lesson. */
export const stepTitle = (id: string) => (isLesson(id) ? inLanguage(lessonOf(id).title) : topicTitle(id, id))

/** Whether some task of the step was never tried. A step whose pack is not read counts as untried. */
export function untried(id: PlanId): boolean {
  const pack = data.pack(id)
  if (!pack) return true
  const solved = data.solvedTasks(id)
  const own = places.skills.filter((s) => s.pack_id === packIdOf(id))
  return pack.tasks.some((task) => !solved.has(task.id) && !own.some((s) => s.task_id === task.id))
}

export type After =
  /** The first step of the goal that still has something new. */
  | { kind: 'step'; id: PlanId }
  /** Every step of the goal was worked through. */
  | { kind: 'done' }
  /** Only the lesson on screen is left: no button. */
  | { kind: 'here' }
  /** No goal made of built-in steps: the lesson itself says what comes next. */
  | { kind: 'none' }

export function after(here: string, order: readonly PlanId[], open: (id: PlanId) => boolean): After {
  if (!order.length) return { kind: 'none' }
  const left = order.filter(open)
  const id = left.find((step) => step !== here)
  if (id) return { kind: 'step', id }
  return { kind: left.length ? 'here' : 'done' }
}

/** What follows the lesson or topic `here` for this learner. A goal of their own has no built-in steps. */
export function nextAfter(here: string): After {
  const own = demoStorage.get('currentGoal')
  const marks = exampleMarks()
  return after(here, own ? [] : planStore.order, (id) => !marks.includes(id) && untried(id))
}

/**
 * Opens the slip the plan speaks of: the missed task alone, in another variant when it has one.
 * The core says when it can be opened: from tomorrow on (D-113).
 * With nothing of the kind, the step itself.
 */
export function openSlip(id: PlanId) {
  const slip = places.skills.find((s) => s.pack_id === packIdOf(id) && s.firm === 1 && s.redo)
  if (!slip) return openLesson(id)
  review.redo(slip.pack_id, slip.task_id)
  router.go('practice', 'review')
}

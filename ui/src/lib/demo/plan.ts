// The starting plan of the reference ("Math for robotics") and the goals' tracks. The plan the
// learner applies is a core plan book in the store; evidence comes from receipts.
import type { Plan, TopicId } from './types'

export const plan: Plan = {
  goal: 'Math for robotics',
  daysPerWeek: 4,
  minutesPerDay: 30,
  weeks: [],
}

export const planGoals = ['Math for robotics', 'Physics and electronics', 'Algorithms and growth']

/**
 * Topics of each goal in learning order (reference `tracks`). Every topic belongs to its goal:
 * growth rates (doubling, halving, linear, quadratic) for algorithms; lines and waves for circuits.
 */
export const planTracks: Readonly<Record<string, readonly TopicId[]>> = {
  'Math for robotics': ['slope', 'parabola', 'sine', 'harmonic'],
  'Physics and electronics': ['slope', 'ohm', 'sine', 'harmonic'],
  'Algorithms and growth': ['powers-of-two', 'binary-search', 'slope', 'parabola'],
}

/**
 * Topics a topic builds on (stage 04 plan graph): a plan node requires those of them that come
 * earlier in the same plan. The tracks above already list every topic after these.
 */
export const topicRequires: Readonly<Partial<Record<TopicId, readonly TopicId[]>>> = {
  parabola: ['slope'],
  ohm: ['slope'],
  harmonic: ['sine'],
  'binary-search': ['powers-of-two'],
}

/** Step name of week 1..4 (reference `steps`). */
export const planSteps = ['Explore the idea', 'Change the parameters', 'Test your understanding', 'Apply what you learned']

export const planDays = [2, 3, 4, 5, 6, 7]
export const planMinutes = [15, 30, 45, 60]

/** What the learner has done in a topic so far. History is kept when the plan changes. */
export interface TopicEvidence {
  /** Pack tasks solved, 0..stepsTotal. */
  stepsDone: number
  stepsTotal: number
  /** Graded attempts in the topic's lessons. */
  attempts: number
  /** A hint was used or a second try was needed. */
  assisted: boolean
  /** Minutes since the topic was solved; undefined while unsolved. */
  solvedMinutesAgo?: number
}

export const noEvidence: TopicEvidence = { stepsDone: 0, stepsTotal: 0, attempts: 0, assisted: false }

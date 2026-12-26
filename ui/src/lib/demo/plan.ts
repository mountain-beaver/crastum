// The starting plan of the reference ("Math for robotics") and the goals' tracks. The plan the
// learner applies is a core plan book in the store; evidence comes from receipts.
import type { Plan, PlanId } from './types'

export const plan: Plan = {
  goal: 'How a neural network learns',
  daysPerWeek: 4,
  minutesPerDay: 30,
  weeks: [],
}

export const planGoals = ['How a neural network learns', 'Calculus from the start', 'Algorithms', 'Math for robotics', 'Physics and electronics', 'Algorithms and growth']

/**
 * Topics of each goal in learning order (reference `tracks`). Every topic belongs to its goal:
 * growth rates (doubling, halving, linear, quadratic) for algorithms; lines and waves for circuits.
 */
export const planTracks: Readonly<Record<string, readonly PlanId[]>> = {
  // The three goals of the built-in lessons (D-122), in learning order.
  'How a neural network learns': [
    'functions', 'derivative', 'chain-rule', 'vectors', 'matrices', 'exponential', 'probability', 'linear-regression', 'loss',
    'gradient-descent', 'neuron', 'backpropagation', 'overfitting', 'softmax', 'embeddings', 'attention', 'transformer',
  ],
  'Calculus from the start': ['functions', 'derivative', 'chain-rule', 'exponential', 'integral'],
  Algorithms: ['complexity', 'recursion', 'hash-table', 'graphs'],
  'Math for robotics': ['slope', 'parabola', 'sine', 'harmonic'],
  'Physics and electronics': ['slope', 'ohm', 'sine', 'harmonic'],
  'Algorithms and growth': ['powers-of-two', 'binary-search', 'slope', 'parabola'],
}

/**
 * Topics a topic builds on (stage 04 plan graph): a plan node requires those of them that come
 * earlier in the same plan. The tracks above already list every topic after these.
 */
export const topicRequires: Readonly<Partial<Record<PlanId, readonly PlanId[]>>> = {
  derivative: ['functions'],
  'chain-rule': ['derivative'],
  integral: ['derivative'],
  vectors: ['functions'],
  matrices: ['vectors'],
  exponential: ['functions'],
  probability: ['functions'],
  'linear-regression': ['derivative'],
  loss: ['linear-regression'],
  'gradient-descent': ['loss'],
  neuron: ['vectors', 'exponential'],
  backpropagation: ['chain-rule', 'gradient-descent', 'neuron'],
  overfitting: ['loss'],
  softmax: ['exponential', 'probability'],
  embeddings: ['vectors'],
  attention: ['embeddings', 'softmax', 'matrices'],
  transformer: ['attention', 'backpropagation'],
  recursion: ['complexity'],
  'hash-table': ['complexity'],
  graphs: ['recursion'],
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

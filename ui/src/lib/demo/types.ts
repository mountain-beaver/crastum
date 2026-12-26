import type { LessonId } from '../lessons/registry'
// Typed shapes of the built-in topics' presentation (titles, the conversation opening, the
// explorer scene) and of what screens show. Tasks, answers and grading come from the packs
// through atlas-core (lib/bridge/port.ts); nothing here decides correctness.

/** Built-in subjects, plus `mine`: the learner's own topics (D-61), listed once there is one. */
export type SubjectId = 'math' | 'physics' | 'cs' | 'mine'

export interface Subject {
  id: SubjectId
  name: string
}

export type TopicId = 'sine' | 'parabola' | 'slope' | 'harmonic' | 'ohm' | 'binary-search' | 'powers-of-two'

/** A step of a plan: a topic, or a built-in lesson (D-122). */
export type PlanId = TopicId | LessonId

/** One reference topic (reference/prototype lessons table). Scene details belong to the lesson agent. */
export interface Topic {
  id: TopicId
  subject: SubjectId
  title: string
  /** Learner's opening question in the conversation. */
  ask: string
  /** Tutor explanation; `**bold**` marks the key term. */
  explain: string
  sceneTitle: string
  /** Slider of the scene: min, max, step and start value. */
  range: { min: number; max: number; step: number; start: number }
}

export interface Thread {
  id: string
  topic: TopicId
  /** Last activity (UTC milliseconds) as the store recorded it; null before the first visit. */
  updatedUtc: number | null
}

/**
 * A topic the learner asked for that no built-in lesson covers (D-61): a thread titled with the
 * learner's words and no lesson yet. The tutor drafts its lesson once a model is connected (05b).
 */
export interface LearnerThread {
  id: string
  topic: null
  title: string
  updatedUtc: number | null
  /** Pinned topics come first in the sidebar. */
  pinned: boolean
}

export type AnyThread = Thread | LearnerThread

export interface PlanWeek {
  week: number
  topic: PlanId
  step: string
  state: 'done' | 'current' | 'next' | 'locked'
  /** Completed share 0..1 where progress exists. */
  progress?: number
}

export interface Plan {
  goal: string
  daysPerWeek: number
  minutesPerDay: number
  weeks: PlanWeek[]
}

export interface Skill {
  group: '0' | '1' | '2' | '3' | '4'
  id: string
  name: string
  purpose: string
  trigger: string
  input: string
  instruction: string
  output: string
  example: string
  check: string
  sample_output: string
}

/** Axis of a lesson scene in plot units, with the values that get a tick label. */
export interface SceneAxis {
  min: number
  max: number
  ticks: number[]
}

/**
 * Lesson scene of a topic: what the slider changes, what the readout shows and how the plot
 * is framed. Values for one slider position come from `sceneState` (sample tables).
 */
export interface SceneSpec {
  /** `circle`: unit circle beside its wave (shared vertical scale). `graph`: one plotted function. */
  kind: 'circle' | 'graph'
  /** Slider parameter: symbol (θ, h, m, U, n), unit suffix (`°`, ` V`, ``) and accessible name. */
  param: { symbol: string; unit: string; name: string }
  /** Readout next to the parameter: a number (`sin θ = 0.819`) or a point (`V = (−1, 0)`). */
  output: { symbol: string; unit: string; form: 'number' | 'point' }
  /** Whole-number inputs: drawn as stems, play steps through them. */
  discrete: boolean
  x: SceneAxis
  y: SceneAxis
  /** Unit appended to the x tick labels (`°` on the wave). */
  xUnit: string
  /** Axis names drawn at the ends of the axes. */
  axisNames: { x: string; y: string }
  /** Data table: column headings (input first) and the inputs listed in every state. */
  table: { columns: string[]; inputs: number[] }
}

export interface ScenePoint {
  x: number
  y: number
}

/** One row of a scene's data table: the input and one value per further column. */
export interface SceneRow {
  input: number
  values: number[]
  current: boolean
}

/** A scene at one slider value: the highlighted point, the readout value, the curve and the table. */
export interface SceneState {
  value: number
  output: number
  point: ScenePoint
  curve: ScenePoint[]
  rows: SceneRow[]
}

/** Lesson details of a topic beyond the conversation text. */
export interface TopicLesson {
  scene: SceneSpec
}

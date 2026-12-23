// "Check understanding" (D-103): the shapes of `practice_from_thread`, `practice_grade_rubric`,
// `practice_approve` and `practice_begin` (desktop/src/tutor/practice.rs). Core tasks are graded
// by atlas-core and feed Review; explain tasks are judged by a model and never do. Every text
// here came from a model: show it as plain text.
import type { NetworkLabel, Preview } from './tutor'

export type PracticeStep =
  /** A task of `Practice.pack`, answered in a core session (`practiceBegin`). */
  | { kind: 'core'; task_id: string }
  /** Answered in the learner's own words; `practiceGrade` compares it with the key points. */
  | { kind: 'explain'; prompt: string; key_points: string[]; sample_answer: string }

export interface Practice {
  title: string
  /** 1 to 3, in the order to show them. */
  steps: PracticeStep[]
  /** The stored pack of the core tasks; null when every step is an explain task. */
  pack: { pack_id: string; rev: number } | null
}

export type RubricVerdict = 'solid' | 'partial' | 'missed'

export interface RubricGrade {
  verdict: RubricVerdict
  /** Always key points of the request, word for word. */
  matched_points: string[]
  missing_points: string[]
  feedback: string
}

export interface PracticeAsk {
  request_id: string
  thread_id: string
  /** 1 to 3. */
  count: number
}

export interface RubricAsk {
  request_id: string
  thread_id: string
  prompt: string
  key_points: string[]
  /** At most 4000 characters. */
  learner_answer: string
}

export interface PracticeBegin {
  thread_id: string
  session_id: string
  pack_id: string
  pack_rev: number
  task_id: string
}

/** `T` is the practice, or the grade of an explain answer. */
export type PracticeReply<T> =
  /** The provider's policy asks first: show the preview, then approve its digest. */
  | { route: 'needs_consent'; preview: Preview; network: NetworkLabel }
  /** Nothing was sent: `needs_model`, `blocked_*`, `practice_no_conversation`, … */
  | { route: 'unavailable'; code: string }
  /** Sent and ended: `valid` with a value, or why there is none (`practice_invalid`, `cancelled`, …). */
  | { route: 'finished'; code: string; value: T | null }

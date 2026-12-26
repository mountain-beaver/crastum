// Shapes the core and the store send over the content port (snake_case, as serialized by
// atlas-core, atlas-store and the desktop host). Both adapters return exactly these:
// the native one from Tauri commands, the web one from the atlas-web bindings and its
// browser store. Nothing here holds an answer key.

import type { Locale } from '../i18n/languages'

export type SceneKind = 'unit_circle' | 'vertex_form' | 'line' | 'harmonic' | 'ohm' | 'halving' | 'powers_of_two'

/** A scene state: integer parameters in pack units (core `SceneState`). */
export interface SceneState {
  kind: SceneKind
  values: number[]
}

export interface ChoiceOption {
  key: string
  text: string
}

/** The answer control a task or item needs (core `InputSpec`). */
export type InputSpec =
  | { kind: 'scene'; scene: SceneKind }
  | { kind: 'choice_index'; options: number }
  | { kind: 'numeric'; unit: string | null }
  | { kind: 'integer' }
  | { kind: 'boolean' }
  | { kind: 'choice'; options: ChoiceOption[] }
  | { kind: 'multi_select'; options: ChoiceOption[] }
  | { kind: 'sequence'; items: ChoiceOption[] }
  | { kind: 'expression'; vars: string[] }
  /** A word or short phrase typed in. `say` tells what to write without giving it away. */
  | { kind: 'text'; say: string; lang: string | null }
  /** Schema 3 families only: one control per named part. No screen draws it yet. */
  | { kind: 'composite'; parts: { name: string; label: string; input: InputSpec }[] }

/** What a learner submits (core `Answer`, wire form). */
export type Answer =
  | { kind: SceneKind; values: number[] }
  | { kind: 'choice'; index: number }
  | { kind: 'numeric'; value: number }
  /** A number field as typed; the core reads it and records the value. */
  | { kind: 'numeric' | 'integer'; text: string }
  | { kind: 'integer'; value: number }
  | { kind: 'boolean'; value: boolean }
  | { kind: 'choice'; key: string }
  | { kind: 'multi_select'; keys: string[] }
  | { kind: 'sequence'; keys: string[] }
  | { kind: 'expression'; text: string }
  | { kind: 'text'; text: string }
  /** "I don't know": only the review takes it, and without evidence. */
  | { kind: 'unknown' }
  | { kind: 'composite'; parts: Record<string, Answer> }

export type Mode = 'guided' | 'solo' | 'review' | 'exam'
/**
 * Levels of the help ladder, lowest first: focus (stored as `attention`), principle, example,
 * solution (stored as `worked_example`, the name old data has). The core decides which is next.
 */
export type HintLevel = 'attention' | 'principle' | 'example' | 'worked_example'

export interface PackRef {
  id: string
  rev: number
  digest: string
}

export interface Table {
  caption: string
  columns: string[]
  rows: (number | string | null)[][]
}

/** A task's scene as views see it (core `SceneView`): never a plot's expression. */
export type SceneView =
  | { type: 'model'; start: SceneState; table: Table | null }
  | { type: 'function_plot'; x: { min: number; max: number }; y: { min: number; max: number }; points: [number, number | null][]; table: Table }
  | { type: 'table_only'; table: Table }

export interface TaskView {
  id: string
  requires: string[]
  title: string
  prompt: string
  scene: SceneView | null
  input: InputSpec
  sources: unknown[]
  /** It has another version to come back with (D-113); absent when it has not. */
  varies?: boolean
}

export interface PackSummary {
  id: string
  rev: number
  digest: string
  title: string
  locale: string
  goals: string[]
  tasks: TaskView[]
}

export interface AssistancePolicy {
  hints: boolean
  tutor: boolean
  [extra: string]: unknown
}

export interface SessionView {
  session_id: string
  pack: PackRef
  task: string
  title: string
  prompt: string
  mode: Mode
  policy: AssistancePolicy
  scene: SceneState | null
  input: InputSpec
  draft_seq: number
  hints_used: number
  /** The level a hint request gives next (`worked_example`: only the confirmed solution is left). */
  next_hint: HintLevel | null
  /** The solution was offered and waits for its one confirmation. */
  solution_offered: boolean
  /** The help already shown in this session, oldest first, as recorded. */
  help: Help[]
  attempts: number
  solved: boolean | null
  can_submit: boolean
  /** Where the episode is; in an exam only whether the answer was given. */
  phase: 'before_commit' | 'open' | 'done'
  /** How the episode ended; null while it is open and while an exam withholds it. */
  outcome: 'independently_solved' | 'solved_by_elimination' | 'solved_with_help' | 'solution_viewed' | 'not_solved' | 'skipped' | 'abandoned' | null
  /** "I'm stuck" presses on this task. */
  stuck: number
  /** Guiding replies of the tutor on this task. */
  guiding_turns: number
}

export interface SessionOpened {
  thread_id: string
  view: SessionView
  task: TaskView
}

export type Feedback =
  | { kind: 'correct' }
  | { kind: 'check_parameter'; param: string }
  | { kind: 'wrong_choice' }
  | { kind: 'wrong_value' }
  | { kind: 'check_position'; position: number }
  /** The learner said "I don't know": nothing was wrong, nothing was shown. */
  | { kind: 'not_known' }

export interface Repair {
  tag: string
  repair: string
}

export interface Receipt {
  session_id: string
  client_event: string
  attempt_id: string
  correct: boolean | null
  feedback: Feedback | null
  hints_at_submission: number
  solved: boolean | null
  misconception: Repair | null
}

export interface SubmitOutcome {
  receipt: Receipt
  replayed: boolean
  next: string | null
}

export type HintContent =
  | { kind: 'focus'; param: string | null; text?: string }
  | { kind: 'text'; text: string }
  | { kind: 'example'; text: string }
  | { kind: 'solution'; goal: SceneState; steps?: string[] }
  | { kind: 'answer'; answer: Answer; steps?: string[] }

/** A granted level of help; `replayed` when it is the record of an earlier delivery. */
export interface Help {
  level: HintLevel
  content: HintContent
  replayed: boolean
}

export type AssessmentKind = 'quick_check' | 'placement' | 'exam' | 'review' | 'delayed_transfer'

export interface ItemView {
  index: number
  total: number
  prompt: string
  answer_kind: string
  input: InputSpec
  scene: SceneView | null
  pending: string
  /** The pack an item comes from in a mixed check (absent in a single-pack run). */
  source?: { pack: string; rev: number } | null
}

export interface RunStatus {
  run_id: string
  thread_id: string | null
  kind: AssessmentKind
  cursor: number
  total: number
  finished: boolean
  current: ItemView | null
  updated_utc: number
}

export interface ItemResult {
  id: string
  prompt: string
  given: Answer
  correct: boolean
  expected: unknown
  explanation: string
  source?: { pack: string; rev: number } | null
}

export interface AssessmentResult {
  score: number
  total: number
  items: ItemResult[]
  finished_utc: number
}

export interface StudyConstraints {
  days_per_week: number
  minutes_per_session: number
  weeks: number
}

export interface PlanNode {
  id: string
  title: string
  requires: string[]
  minutes: number
}

export interface PlanContent {
  goal: string
  constraints: StudyConstraints
  nodes: PlanNode[]
  placed: string[]
}

export interface PlanRevision {
  rev: number
  parent: number | null
  content: PlanContent
}

export interface PlanBook {
  revisions: PlanRevision[]
  active: number | null
}

export interface Proposal {
  base: number | null
  content: PlanContent
  budget: unknown
  schedule: unknown
  diff: unknown[]
}

export type ThreadKind = 'lesson' | 'own'

/** How the tutor answers in a thread's free chat. */
export type ChatMode = 'explain' | 'guided' | 'solo'

export interface ThreadSummary {
  id: string
  subject: string
  title: string
  kind: ThreadKind
  topic: string | null
  created_utc: number
  updated_utc: number
  archived: boolean
  /** Pinned threads come first in the list. */
  pinned: boolean
  chat_mode: ChatMode
  /** The learner's folder of a topic or a ready lesson (D-118). The web store has the field only once a place was chosen. */
  folder_id?: string | null
  /** The learner chose the place (the app only; read it with `isPlaced`). */
  placed?: boolean
  /** Everyday words the topic may be looked for by (D-121). */
  search_words?: string[]
}

export interface ThreadState {
  thread_id: string
  session_id: string | null
  note: string
  draft: string
  scene: unknown
  view: unknown
  seq: number
  updated_utc: number
}

export type MessageKind = 'learner' | 'tutor' | 'system'

export interface Message {
  id: string
  thread_id: string
  ordinal: number
  kind: MessageKind
  body: string
  attachment: unknown
  status: 'complete' | 'interrupted'
  attempt_id: string | null
  created_utc: number
}

export interface MessageSearchHit {
  thread_id: string
  message_id: string
  snippet: string
}

export interface ThreadDetail {
  thread: ThreadSummary
  state: ThreadState | null
  messages: Message[]
  session: SessionOpened | null
  session_error: string | null
  runs: RunStatus[]
  run_errors: string[]
}

export interface Note {
  id: string
  topic: string | null
  thread_id: string | null
  body: string
  updated_utc: number
}

export type Theme = 'dark' | 'light' | 'auto'
export type StudyMode = 'guided' | 'solo'

export type PlanView = 'list' | 'graph'

/** Interface language; `auto` follows the system. */
export type { Locale }

export interface Preferences {
  theme: Theme
  grid: boolean
  mode: StudyMode
  skills_off: string[]
  /** How My plan › Curriculum shows the path (stage 04). */
  plan_view: PlanView
  locale: Locale
}

export type PreferencePatch = Partial<Preferences>

export interface Inventory {
  threads: number
  thread_states: number
  messages: number
  notes: number
  sessions: number
  attempts: number
  assessment_runs: number
  open_runs: number
  plan_revisions: number
  preferences: number
  folders?: number
  goals?: number
}

export interface StoreStatus {
  schema_version: number
  supported_version: number
  data_rev: number
  last_saved_utc: number
  inventory: Inventory
}

export interface Conflicts {
  total: number
  threads: string[]
  notes: string[]
  runs: string[]
  packs: string[]
  preferences: string[]
  plan: boolean
  folders?: string[]
  goals?: string[]
  /** Review answers under an event both sides hold with another record (stage 04). */
  review_answers: string[]
  /** Evidence of an answer both sides hold with other values (stage 04). */
  evidence: string[]
}

export interface RestorePreview {
  token: string
  exported_utc: number
  schema: number
  current: Inventory
  incoming: Inventory
  merge_adds: Inventory
  conflicts: Conflicts
  new_packs: { id: string; rev: number; digest: string; title: string; allowed: boolean }[]
  replaced_packs: string[]
}

export type RestoreMode = 'keep' | 'merge' | 'replace'

export interface RestoreReceipt {
  mode: RestoreMode
  changed: boolean
  safety_copy: string | null
  inventory: Inventory
}

export interface SavedFile {
  file_name: string
  bytes: number
}

/** Structured detail of an error (core `ErrorDetail`): where an expression failed. */
export interface ExpressionDetail {
  kind: 'expression'
  code: string
  at?: number
  expected?: string
  token?: string
}

/** A typed answer close to the accepted one: refused, and no attempt was recorded. */
export interface NotAskedDetail {
  kind: 'not_asked'
  why: 'other' | 'case' | 'spelling' | 'separator' | 'number' | 'whole'
}

// ---------------------------------------------------------------- stage 04: learning loop
// docs/learning.md. Every value below is computed by atlas-core (native host or WASM).

/** The learner's reasoning and confidence on an answer (D-62); never read by grading. */
export interface AnswerEvidence {
  reasoning?: string
  /** 1 = guessing … 5 = certain. */
  confidence?: number
}

export type Grade = 'not_yet' | 'assisted' | 'weak_first_try' | 'after_retries' | 'first_try' | 'delayed_transfer'
export type ReviewKind = 'review' | 'delayed_transfer'
export type ReviewRating = 'again' | 'hard' | 'good' | 'easy'

/** FSRS review memory of one skill (core `ReviewState`). */
export interface ReviewState {
  due_utc: number
  reps: number
  lapses: number
  last_utc: number
  scheduler: { name: string; version: number; params: string }
  memory?: { stability: number; difficulty: number }
  first_success_utc?: number
  transfer_utc?: number
  last_grade?: Grade
}

export interface QueueEntry {
  pack: string
  task: string
  kind: ReviewKind
  /** `ahead`: not due yet, taken early (scoped review with `ahead`). */
  reason: 'due' | 'transfer' | 'repair' | 'ahead'
  tag?: string
  occurrences?: number
  due_utc: number
  pack_rev: number
  pack_title: string
  /** Which version of the task `task_view` is: 0 is the task itself. */
  variant: number
  task_view: TaskView
}

export interface ReviewQueue {
  items: QueueEntry[]
  remaining_today: number
  held_back: number
  answered_today: number
  limit: number
  next_due_utc: number | null
}

export interface ReviewReceipt {
  pack: string
  rev: number
  task: string
  kind: ReviewKind
  correct: boolean
  feedback: Feedback
  misconception: Repair | null
  grade: Grade
  rating: ReviewRating
  due_utc: number
  explanation: string
  /** The right answer of a wrong one; absent when right, or when there is none to read. */
  expected?: Answer
}

export interface ReviewAnswerOutcome {
  receipt: ReviewReceipt
  replayed: boolean
}

export interface ReviewAnswer {
  pack_id: string
  pack_rev: number
  task_id: string
  kind: ReviewKind
  client_event: string
  answer: Answer
  /** The queue entry's `variant`: the answer is graded against that version. */
  variant: number
  evidence?: AnswerEvidence
}

/** A stored review answer (export version 2, `review_answers`). */
export interface ReviewAnswerRecord {
  client_event: string
  pack: [string, number]
  task: string
  kind: ReviewKind
  answer: Answer
  /** Left out when 0. */
  variant?: number
  grade: Grade
  due_utc: number
  submitted_utc: number
}

/** Stored evidence (export version 2, `evidence`): an attempt's, or a run item's. */
export interface EvidenceRecord {
  attempt_id?: string
  run_id?: string
  item?: number
  topic: string
  reasoning?: string
  confidence?: number
  recorded_utc: number
}

export interface LevelCount {
  confidence: number
  answered: number
  correct: number
}

export interface TopicCalibration {
  topic: string
  answered: number
  correct: number
  levels: LevelCount[]
  sure_but_wrong: number
  unsure_but_right: number
  mean_confidence: number
}

export type MapCategory = 'unknown' | 'not_yet' | 'assisted' | 'after_retries' | 'first_try' | 'delayed_transfer'

export interface MapNode {
  id: string
  title: string
  category: MapCategory
  weak: boolean
  /** Not credited, but the right answer was reached after a wrong pick. */
  corrected: boolean
  goal: boolean
  ready: boolean
  evidence: number
  last_utc: number | null
  layer: number
  order: number
}

export interface GraphLink {
  from: string
  to: string
  met: boolean
}

export interface KnowledgeMap {
  pack: string
  rev: number
  title: string
  nodes: MapNode[]
  links: GraphLink[]
  layers: number
  counts: Partial<Record<MapCategory, number>>
}

export type PlanNodeState = 'done' | 'current' | 'next' | 'locked'

export interface PlanGraphNode {
  id: string
  title: string
  minutes: number
  state: PlanNodeState
  placed: boolean
  layer: number
  order: number
  position: number
}

export interface PlanGraph {
  goal: string
  nodes: PlanGraphNode[]
  links: GraphLink[]
  layers: number
  current: string | null
}

export interface MixedCheckStart {
  run_id: string
  thread_id?: string | null
  kind: AssessmentKind
  packs: { pack_id: string; pack_rev: number }[]
  per_pack?: number
  seed?: number
}

export type SolidShape = 'cylinder' | 'cone'

export interface LabControls {
  shape: SolidShape
  radius_cm: number
  height_cm: number
  slice_percent: number
}

export interface LabReading {
  measurements: { volume_in_pi_cm3: number; slice_radius_cm: number; slice_area_in_pi_cm2: number }
  table: Table
}

/** Error payload of both hosts (desktop `CommandError`, atlas-web `WebError`). */
export interface ErrorPayload {
  code: string
  message: string
  retryable: boolean
  detail?: unknown
  answer?: ExpressionDetail | NotAskedDetail
}

// Subjects, folders, goals and skills (D-118): the wire contract of the host commands named here.
// The host keeps the data, the core decides what holds and what comes next.

/** Subjects of the app. A topic without one yet is `null` and is shown under `other`. */
export const SUBJECTS = ['languages', 'mathematics', 'physics', 'computing', 'ai', 'chemistry', 'biology', 'history', 'economics', 'other'] as const
export type Subject = (typeof SUBJECTS)[number]

/** A learner's folder of topics. */
export interface Folder {
  id: string
  name: string
  subject: Subject
  /** Day of the test, `YYYY-MM-DD` in the learner's calendar. No review is put later than the day before. */
  test_date: string | null
  created_utc: number
}

/** `folder_save`: without `id` a new folder. Moving a folder to another subject moves its topics. */
export interface FolderSave {
  id?: string
  name: string
  subject: Subject
  test_date: string | null
}

/** `thread_place`: a folder decides the subject; `folder_id: null` takes the topic out. */
export interface ThreadPlace {
  thread_id: string
  subject: Subject
  folder_id: string | null
}

/** Where a review, a plan or a list looks. */
export type Scope = { kind: 'subject'; subject: Subject } | { kind: 'folder'; folder_id: string }

/**
 * How firmly a skill sits: 0 new, 1 slips (the last answer was wrong), 2 settling, 3 holds (right
 * answers on two different days or more, the last one right), 4 holds firmly (3 and an interval of
 * two weeks or more).
 */
export type Firmness = 0 | 1 | 2 | 3 | 4

/** `skill_list`: every card of the review with its place. */
export interface SkillRow {
  pack_id: string
  task_id: string
  title: string
  /** The topic it was asked in, when this device knows it. */
  thread_id: string | null
  subject: Subject
  folder_id: string | null
  due_utc: number
  /** Due now, by the same rule as the review queue. */
  due: boolean
  /** Can be practised today: due, or ahead of its day (not answered today). */
  ready: boolean
  /** A slip on it can be worked on now: ready, or the task has another variant. */
  redo?: boolean
  /** Missed three times or more and still not holding. */
  shaky?: boolean
  firm: Firmness
}

/** Names a task of a pack. */
export interface TaskRef {
  pack_id: string
  task_id: string
}

/** Why a task is taken out of the review (D-135). */
export type WithdrawReason = 'answer' | 'unclear' | 'off_topic'

/** `withdrawn_list`: a task that is out of the review, the latest first. */
export interface WithdrawnTask extends TaskRef {
  title: string
  prompt: string
  /** None for a reason of a later version. */
  reason: WithdrawReason | null
  withdrawn_utc: number
}

/**
 * What a topic keeps on this device beside its conversation: the open check, the answer typed into
 * its own task, the points of the last check. Any stored value may be damaged or of another version:
 * read it with a check, and take a bad one for none.
 */
export type AsideKey = 'check' | 'answer' | 'points'

/** The value under `points`. The host sends the texts that are `open` or `compared` with the next check (D-134). */
export type KeptPoint = { text: string; state: 'solved' | 'tomorrow' | 'compared' | 'open' }

/** One step of a goal. */
export interface GoalStep {
  id: string
  title: string
  about: string
  minutes: number
  /** Ids of the steps it builds on. */
  requires: string[]
  /** The learner said they know it. */
  known: boolean
  /** The topic opened for it. */
  thread_id: string | null
  /** Computed: settled, due for review, being learned, the one to do next, planned. */
  state: 'settled' | 'review' | 'learning' | 'next' | 'planned'
}

/** A goal with its route (`goal_list`, `goal_save`, `goal_step`). */
export interface Goal {
  id: string
  name: string
  about: string
  subject: Subject
  /** The folder the plan belongs to: its test date bounds the plan. */
  folder_id: string | null
  steps: GoalStep[]
  /** Why the next step was chosen, for one line under it. */
  reason: 'gap' | 'prerequisite' | 'order' | null
  created_utc: number
}

/** `goal_draft` asks the model for a route; the reply is checked and shown before `goal_save`. */
export interface GoalDraftRequest {
  request_id: string
  goal: string
  subject: Subject | null
  folder_id: string | null
  ui_locale: string
}
export interface GoalDraft {
  name: string
  about: string
  subject: Subject
  steps: { id: string; title: string; about: string; minutes: number; requires: string[] }[]
}
export type GoalDraftReply = { status: 'ready'; draft: GoalDraft } | { status: 'failed'; code: string }

/** `goal_step`: marks a step as known or ties it to the topic opened for it. */
export interface GoalStepUpdate {
  goal_id: string
  step_id: string
  known?: boolean
  thread_id?: string | null
}

/**
 * `topic_label`: after the first finished reply of an own topic the model names it, picks a subject
 * and lists the everyday words it may be looked for by. The words come back as `search_words` of a
 * thread in `thread_list`; the ordinary local search reads them (D-121).
 */
export type TopicLabelReply = { status: 'ready'; title: string; subject: Subject } | { status: 'skipped' | 'failed'; code?: string }

/** The desktop commands, as methods of a port. The web demo has the same without the model calls. */
export interface PlacesPort {
  folderList(): Promise<Folder[]>
  folderSave(r: FolderSave): Promise<Folder>
  /** The topics stay. */
  folderDelete(r: { id: string }): Promise<void>
  threadPlace(r: ThreadPlace): Promise<void>
  skillList(r: { day_start_utc: number }): Promise<SkillRow[]>
  /** Out of the review; its history stays. Again with another reason changes the reason. */
  taskWithdraw(r: TaskRef & { reason: WithdrawReason }): Promise<void>
  /** Back into the review, where its card stood. */
  taskRestore(r: TaskRef): Promise<void>
  withdrawnList(): Promise<WithdrawnTask[]>
  threadAsideGet(r: { thread_id: string; key: AsideKey }): Promise<unknown>
  /** `null` forgets the value. At most 256 KB as JSON. */
  threadAsidePut(r: { thread_id: string; key: AsideKey; value: unknown }): Promise<void>
  goalList(r: { day_start_utc: number }): Promise<Goal[]>
  goalDraft(r: GoalDraftRequest): Promise<GoalDraftReply>
  goalDraftCancel(r: { request_id: string }): Promise<void>
  goalSave(r: { id?: string; draft: GoalDraft; folder_id: string | null }): Promise<Goal>
  goalStep(r: GoalStepUpdate): Promise<Goal>
  goalDelete(r: { id: string }): Promise<void>
  topicLabel(r: { request_id: string; thread_id: string; ui_locale: string }): Promise<TopicLabelReply>
}

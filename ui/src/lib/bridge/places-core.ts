// What the core computes and checks for the places of the web demo: how firmly each skill sits,
// where every step of a goal stands, and what a folder or a route may hold. TypeScript never
// computes these: a build whose core lacks a computation answers "not available" (no skill rows,
// every step still planned).
import { bind } from './webstore-checks'
import type { Goal, SkillRow } from './places'
import type { ReviewAnswerRecord, ThreadSummary } from './wire'

/** The bindings asked of atlas-web (JSON text in, `{ok}`/`{err}` text out). */
export interface PlacesCore {
  skillList?(req: string): string
  goalView?(req: string): string
  goalCheck(req: string): string
  folderCheck(req: string): string
}

/** What both computations read of the learner's data. */
export interface LearnerFacts {
  day_start_utc: number
  now: number
  reviews: unknown[]
  sessions: string[]
  review_answers: ReviewAnswerRecord[]
  /** Skills taken out of the review. */
  withdrawn: string[]
  runs: unknown[]
  threads: { id: string; kind: string; topic: string | null; subject: string; folder_id: string | null }[]
  folders: unknown[]
}

export interface StoredStep {
  id: string
  title: string
  about: string
  minutes: number
  requires: string[]
  known: boolean
  thread_id: string | null
}

/** A goal as it is stored: everything but what the core computes. */
export type StoredGoal = Omit<Goal, 'steps' | 'reason'> & { steps: StoredStep[] }

/** Topics as the core reads them: the one used last at the end. */
export function threadFacts(threads: readonly ThreadSummary[]): LearnerFacts['threads'] {
  return [...threads]
    .sort((a, b) => a.updated_utc - b.updated_utc)
    .map((t) => ({ id: t.id, kind: t.kind, topic: t.topic, subject: t.subject, folder_id: t.folder_id ?? null }))
}

export function skillRows(core: PlacesCore, facts: LearnerFacts): SkillRow[] {
  return core.skillList ? bind<SkillRow[]>(core.skillList, facts) : []
}

export function goalViews(core: PlacesCore, facts: LearnerFacts, goals: StoredGoal[]): Goal[] {
  if (core.goalView) return bind<Goal[]>(core.goalView, { ...facts, goals })
  return goals.map((g) => ({ ...g, reason: null, steps: g.steps.map((s) => ({ ...s, state: 'planned' as const })) }))
}

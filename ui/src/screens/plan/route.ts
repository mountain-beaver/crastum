// The states of the steps of the built-in plan. This mirrors `route()` of crates/core/src/goals.rs (D-118),
// in the same order and with the same meaning: change both together.
import type { Goal, GoalStep, SkillRow } from '../../lib/bridge/places'

const SLIPS = 1
const HOLDS = 3

export interface StepFacts {
  id: string
  requires: readonly string[]
  /** The learner said they know it. */
  known: boolean
  /** The topic of the step is there. */
  opened: boolean
  /** The skills answered in it. */
  skills: readonly (Pick<SkillRow, 'firm' | 'due'> & { redo?: boolean })[]
  /** Some task of its pack was never tried. Built-in steps only: a saved goal has no task list. */
  unfinished?: boolean
}

/** A due review does not take "settled" back from what builds on the step. */
const isSettled = (s: StepFacts) => s.known || (s.opened && !s.unfinished && s.skills.length > 0 && s.skills.every((k) => k.firm >= HOLDS))

/** A wrong last answer whose review can be opened now. */
const slips = (k: StepFacts['skills'][number]) => k.firm === SLIPS && k.redo !== false

/** Answered, nothing due, no slip to work on: what builds on it may begin today, its own state stays "learning". */
const isPassed = (s: StepFacts) =>
  s.opened && !s.unfinished && s.skills.length > 0 && s.skills.every((k) => (k.firm > SLIPS || (k.firm === SLIPS && !slips(k))) && !k.due)

export function route(steps: readonly StepFacts[]): { states: GoalStep['state'][]; reason: Goal['reason'] } {
  const settled = new Set(steps.filter(isSettled).map((s) => s.id))
  const done = new Set(steps.filter((s) => isSettled(s) || isPassed(s)).map((s) => s.id))
  const free = (s: StepFacts) => !done.has(s.id) && s.requires.every((r) => done.has(r))
  // Everything the opened, unsettled steps build on. From the last step back each step is seen after all that require it.
  const wanted = new Set<string>()
  for (const s of [...steps].reverse()) {
    if (!settled.has(s.id) && (s.opened || wanted.has(s.id))) for (const r of s.requires) wanted.add(r)
  }
  const tries: [NonNullable<Goal['reason']>, (s: StepFacts) => boolean][] = [
    ['gap', (s) => s.opened && s.skills.some(slips)],
    ['prerequisite', (s) => wanted.has(s.id)],
    ['order', () => true],
  ]
  let next = -1
  let reason: Goal['reason'] = null
  for (const [why, fits] of tries) {
    next = steps.findIndex((s) => free(s) && fits(s))
    if (next >= 0) {
      reason = why
      break
    }
  }
  const states = steps.map((s, i): GoalStep['state'] => {
    if (s.known) return 'settled'
    if (i === next) return 'next'
    if (s.opened && s.skills.some((k) => k.due)) return 'review'
    if (isSettled(s)) return 'settled'
    return s.opened ? 'learning' : 'planned'
  })
  return { states, reason }
}

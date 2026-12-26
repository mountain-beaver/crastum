// Snapshot, strict parsing, core-wins hydration, and kept points for a talk's check
// (practice.svelte.ts). Stored values come from local device storage and may be damaged
// or from another version: every parser takes `unknown`, never throws, and rejects bad data.
import type { KeptPoint } from '../../lib/bridge/places'
import type { Practice, PracticeStep, RubricGrade, RubricVerdict, Takeaway } from '../../lib/bridge/practice'
import type { Answer, InputSpec, Receipt, SessionOpened } from '../../lib/bridge/wire'
import { emptyDraft, type AnswerDraft } from '../../lib/data/answer'
import { SubmitGate } from '../../lib/data/submit'
import type { CoreStep, ExplainStep, PointFate, PracticePoint, PracticeSummary, StepState, StepStatus } from './practice.svelte'

export const CHECK_VERSION = 1

export interface KeptCoreStep {
  kind: 'core'
  status: StepStatus
  task_id: string
  session_id: string | null
  draft: AnswerDraft
  correct: boolean | null
  solved: boolean
  independent: boolean
  helped: boolean
  missed: boolean
  scheduled: boolean
  revealTried: boolean
  tried: { receipt: Receipt; answer: Answer }[]
}

export interface KeptExplainStep {
  kind: 'explain'
  status: 'open' | 'done' | 'skipped'
  text: string
  grade: RubricGrade | null
}

export type KeptStep = KeptCoreStep | KeptExplainStep

export interface CheckSnapshot {
  v: 1
  phase: 'open' | 'summary'
  after: string | null
  practice: Practice
  index: number
  saved: boolean
  steps: KeptStep[]
}

export interface PracticeSnapshotSource {
  phase: string
  after: string | null
  practice: Practice | null
  steps: readonly StepState[]
  index: number
  saved: boolean
}

const VERDICTS: readonly RubricVerdict[] = ['solid', 'partial', 'missed']
const CORE_STATUSES: readonly StepStatus[] = ['open', 'done', 'skipped', 'withdrawn']
const EXPLAIN_STATUSES: readonly KeptExplainStep['status'][] = ['open', 'done', 'skipped']

const isRecord = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v)
const isStringArray = (v: unknown): v is string[] => Array.isArray(v) && v.every((x) => typeof x === 'string')

export function cloneDraft(d: AnswerDraft): AnswerDraft {
  return { text: d.text, key: d.key, keys: [...d.keys], order: [...d.order], bool: d.bool }
}

/** Validates an AnswerDraft from untrusted JSON without throwing. */
export function parseDraft(v: unknown): AnswerDraft | null {
  if (!isRecord(v)) return null
  if (typeof v.text !== 'string') return null
  if (v.key !== null && typeof v.key !== 'string') return null
  if (!isStringArray(v.keys) || !isStringArray(v.order)) return null
  if (v.bool !== null && typeof v.bool !== 'boolean') return null
  return { text: v.text, key: v.key, keys: [...v.keys], order: [...v.order], bool: v.bool }
}

/** Fits a restored draft to the current InputSpec so stale keys or order never leak in. */
export function normalizeDraft(spec: InputSpec, d: AnswerDraft): AnswerDraft {
  const base = emptyDraft(spec)
  switch (spec.kind) {
    case 'numeric':
    case 'integer':
    case 'expression':
    case 'text':
      return { ...base, text: d.text }
    case 'choice':
      return { ...base, key: d.key !== null && spec.options.some((o) => o.key === d.key) ? d.key : null }
    case 'choice_index': {
      const idx = d.key !== null && /^\d+$/.test(d.key) ? Number(d.key) : -1
      return { ...base, key: idx >= 0 && idx < spec.options ? String(idx) : null }
    }
    case 'boolean':
      return { ...base, bool: d.bool }
    case 'multi_select': {
      const valid = new Set(spec.options.map((o) => o.key))
      const seen = new Set<string>()
      const keys = d.keys.filter((k) => valid.has(k) && !seen.has(k) && (seen.add(k), true))
      return { ...base, keys }
    }
    case 'sequence': {
      const valid = new Set(spec.items.map((i) => i.key))
      const ok = d.order.length === valid.size && new Set(d.order).size === valid.size && d.order.every((k) => valid.has(k))
      return { ...base, order: ok ? [...d.order] : base.order }
    }
    default:
      return base
  }
}

/** True when the learner has nothing typed or picked for this input kind. */
export function isEmptyDraft(spec: InputSpec, d: AnswerDraft): boolean {
  switch (spec.kind) {
    case 'numeric':
    case 'integer':
    case 'expression':
    case 'text':
      return d.text === ''
    case 'choice':
    case 'choice_index':
      return d.key === null
    case 'boolean':
      return d.bool === null
    case 'multi_select':
      return d.keys.length === 0
    case 'sequence':
      return d.order.length === spec.items.length && d.order.every((k, i) => k === spec.items[i].key)
    default:
      return true
  }
}

function clonePractice(p: Practice): Practice {
  return {
    title: p.title,
    pack: p.pack ? { pack_id: p.pack.pack_id, rev: p.pack.rev } : null,
    steps: p.steps.map((s) =>
      s.kind === 'core'
        ? { kind: 'core', task_id: s.task_id }
        : { kind: 'explain', prompt: s.prompt, key_points: [...s.key_points], sample_answer: s.sample_answer },
    ),
    ...(p.takeaways ? { takeaways: p.takeaways.map((x) => ({ text: x.text, tasks: [...x.tasks] })) } : {}),
  }
}

function cloneGrade(g: RubricGrade): RubricGrade {
  return { verdict: g.verdict, matched_points: [...g.matched_points], missing_points: [...g.missing_points], feedback: g.feedback }
}

/** Serializes an open or summary PracticeFlow. Never includes confidence or grading state. */
export function snapshotPractice(flow: PracticeSnapshotSource): CheckSnapshot | null {
  if ((flow.phase !== 'open' && flow.phase !== 'summary') || !flow.practice || !flow.steps.length) return null
  if (flow.steps.length !== flow.practice.steps.length) return null
  const index = Math.max(0, Math.min(flow.index, flow.steps.length - 1))
  const steps: KeptStep[] = flow.steps.map((s) => {
    if (s.kind === 'explain') {
      return {
        kind: 'explain',
        status: s.status === 'done' && s.grade ? 'done' : s.status === 'skipped' ? 'skipped' : 'open',
        text: s.text,
        grade: s.grade ? cloneGrade(s.grade) : null,
      }
    }
    return {
      kind: 'core',
      status: s.status,
      task_id: s.task_id,
      session_id: s.session?.view.session_id ?? null,
      draft: cloneDraft(s.draft),
      correct: s.correct,
      solved: s.solved,
      independent: s.independent,
      helped: s.helped,
      missed: s.missed,
      scheduled: s.scheduled,
      revealTried: s.revealTried,
      // Through JSON: these are reactive objects, which structuredClone refuses.
      tried: JSON.parse(JSON.stringify(s.tried)) as KeptCoreStep['tried'],
    }
  })
  return { v: CHECK_VERSION, phase: flow.phase, after: flow.after, practice: clonePractice(flow.practice), index, saved: flow.saved, steps }
}

function parsePracticeStep(v: unknown): PracticeStep | null {
  if (!isRecord(v)) return null
  if (v.kind === 'core') return typeof v.task_id === 'string' && v.task_id ? { kind: 'core', task_id: v.task_id } : null
  if (v.kind === 'explain') {
    if (typeof v.prompt !== 'string' || !isStringArray(v.key_points) || typeof v.sample_answer !== 'string') return null
    return { kind: 'explain', prompt: v.prompt, key_points: [...v.key_points], sample_answer: v.sample_answer }
  }
  return null
}

function parsePractice(v: unknown): Practice | null {
  if (!isRecord(v) || typeof v.title !== 'string' || !Array.isArray(v.steps) || !v.steps.length) return null
  const steps: PracticeStep[] = []
  for (const item of v.steps) {
    const parsed = parsePracticeStep(item)
    if (!parsed) return null
    steps.push(parsed)
  }
  let pack: Practice['pack'] = null
  if (v.pack !== null) {
    if (!isRecord(v.pack) || typeof v.pack.pack_id !== 'string' || !v.pack.pack_id) return null
    if (typeof v.pack.rev !== 'number' || !Number.isSafeInteger(v.pack.rev) || v.pack.rev < 0) return null
    pack = { pack_id: v.pack.pack_id, rev: v.pack.rev }
  }
  if (!pack && steps.some((s) => s.kind === 'core')) return null
  let takeaways: Takeaway[] | undefined
  if (v.takeaways !== undefined) {
    if (!Array.isArray(v.takeaways)) return null
    takeaways = []
    for (const item of v.takeaways) {
      if (!isRecord(item) || typeof item.text !== 'string' || !Array.isArray(item.tasks)) return null
      if (!item.tasks.every((n) => typeof n === 'number' && Number.isInteger(n))) return null
      takeaways.push({ text: item.text, tasks: [...item.tasks] })
    }
  }
  return { title: v.title, steps, pack, ...(takeaways ? { takeaways } : {}) }
}

function parseGrade(v: unknown): RubricGrade | null {
  if (!isRecord(v) || !VERDICTS.includes(v.verdict as RubricVerdict)) return null
  if (!isStringArray(v.matched_points) || !isStringArray(v.missing_points) || typeof v.feedback !== 'string') return null
  return { verdict: v.verdict as RubricVerdict, matched_points: [...v.matched_points], missing_points: [...v.missing_points], feedback: v.feedback }
}

function parseTried(v: unknown): { receipt: Receipt; answer: Answer }[] | null {
  if (!Array.isArray(v)) return null
  const out: { receipt: Receipt; answer: Answer }[] = []
  for (const item of v) {
    if (!isRecord(item) || !isRecord(item.receipt) || !isRecord(item.answer)) return null
    const r = item.receipt
    if (typeof r.session_id !== 'string' || typeof r.attempt_id !== 'string' || typeof r.hints_at_submission !== 'number') return null
    if (r.correct !== null && typeof r.correct !== 'boolean') return null
    if (r.solved !== null && typeof r.solved !== 'boolean') return null
    if (typeof item.answer.kind !== 'string') return null
    out.push({ receipt: r as unknown as Receipt, answer: item.answer as unknown as Answer })
  }
  return out
}

function parseKeptStep(v: unknown, expected: PracticeStep): KeptStep | null {
  if (!isRecord(v) || v.kind !== expected.kind) return null
  if (expected.kind === 'explain') {
    if (!EXPLAIN_STATUSES.includes(v.status as KeptExplainStep['status']) || typeof v.text !== 'string') return null
    const grade = v.grade === null ? null : parseGrade(v.grade)
    if (v.grade !== null && !grade) return null
    if (v.status === 'done' && !grade) return null
    return { kind: 'explain', status: v.status as KeptExplainStep['status'], text: v.text, grade }
  }
  if (!CORE_STATUSES.includes(v.status as StepStatus) || v.task_id !== expected.task_id) return null
  if (v.session_id !== null && (typeof v.session_id !== 'string' || !v.session_id)) return null
  const draft = parseDraft(v.draft)
  const tried = parseTried(v.tried)
  if (!draft || !tried) return null
  if (v.correct !== null && typeof v.correct !== 'boolean') return null
  const bools = [v.solved, v.independent, v.helped, v.missed, v.scheduled, v.revealTried]
  if (!bools.every((b) => typeof b === 'boolean')) return null
  return {
    kind: 'core',
    status: v.status as StepStatus,
    task_id: expected.task_id,
    session_id: v.session_id,
    draft,
    correct: v.correct,
    solved: v.solved as boolean,
    independent: v.independent as boolean,
    helped: v.helped as boolean,
    missed: v.missed as boolean,
    scheduled: v.scheduled as boolean,
    revealTried: v.revealTried as boolean,
    tried,
  }
}

/** Strict check of stored JSON: wrong version or shape returns null, never throws. */
export function parseCheckSnapshot(raw: unknown): CheckSnapshot | null {
  try {
    if (!isRecord(raw) || raw.v !== CHECK_VERSION) return null
    if (raw.phase !== 'open' && raw.phase !== 'summary') return null
    if (raw.after !== null && typeof raw.after !== 'string') return null
    if (typeof raw.saved !== 'boolean') return null
    const practice = parsePractice(raw.practice)
    if (!practice || !Array.isArray(raw.steps) || raw.steps.length !== practice.steps.length) return null
    if (typeof raw.index !== 'number' || !Number.isInteger(raw.index) || raw.index < 0 || raw.index >= raw.steps.length) return null
    const steps: KeptStep[] = []
    for (let i = 0; i < raw.steps.length; i++) {
      const parsed = parseKeptStep(raw.steps[i], practice.steps[i])
      if (!parsed) return null
      steps.push(parsed)
    }
    return { v: CHECK_VERSION, phase: raw.phase, after: raw.after, practice, index: raw.index, saved: raw.saved, steps }
  } catch {
    return null
  }
}

function applySessionView(step: CoreStep, opened: SessionOpened, keptIndependent: boolean) {
  const view = opened.view
  const hintsUsed = (view.hints_used ?? 0) || view.help.length
  const missedNow = view.outcome === 'solution_viewed' || view.attempts > (view.solved ? 1 : 0)
  // Core's view wins over the snapshot for everything recorded in the session.
  step.missed = missedNow
  step.scheduled = missedNow || view.outcome === 'independently_solved' || view.outcome === 'solved_with_help'
  if (view.solved === true) {
    step.solved = true
    step.correct = true
    step.helped = view.outcome === 'solved_with_help' || (view.outcome !== 'independently_solved' && hintsUsed > 0)
    step.independent = !step.helped && !step.missed && view.attempts <= 1 && (view.outcome === 'independently_solved' || (view.outcome === null && keptIndependent))
    if (step.status !== 'withdrawn') step.status = 'done'
    return
  }
  step.solved = false
  step.independent = false
  step.helped = false
  if (view.outcome === 'solution_viewed' || view.phase === 'done') {
    if (step.status !== 'withdrawn') step.status = 'done'
    return
  }
  if (step.status === 'done') step.status = 'open'
  if (view.attempts === 0) {
    step.correct = null
    step.tried = []
  }
}

function hydrateCoreStep(kept: KeptCoreStep, opened: SessionOpened | null): CoreStep {
  const step: CoreStep = {
    kind: 'core',
    status: kept.status,
    task_id: kept.task_id,
    session: opened,
    loading: false,
    draft: opened ? normalizeDraft(opened.view.input, kept.draft) : cloneDraft(kept.draft),
    error: null,
    unchanged: false,
    near: null,
    busy: false,
    hintBusy: false,
    correct: kept.correct,
    solved: kept.solved,
    independent: kept.independent,
    helped: kept.helped,
    missed: kept.missed,
    scheduled: kept.scheduled,
    tried: kept.tried,
    gate: new SubmitGate(),
    hintEvent: null,
    solutionEvent: null,
    revealTried: kept.revealTried,
  }
  if (opened) applySessionView(step, opened, kept.independent)
  return step
}

/** Builds live StepState objects from a validated snapshot and freshly opened core sessions. */
export function hydrateCheckSteps(snap: CheckSnapshot, opened: ReadonlyMap<number, SessionOpened>): StepState[] {
  return snap.steps.map((kept, i) => {
    const def = snap.practice.steps[i]
    if (kept.kind === 'explain' && def.kind === 'explain') {
      const step: ExplainStep = {
        kind: 'explain',
        status: kept.status === 'done' && kept.grade ? 'done' : kept.status === 'skipped' ? 'skipped' : 'open',
        prompt: def.prompt,
        key_points: [...def.key_points],
        sample_answer: def.sample_answer,
        text: kept.text,
        grading: false,
        grade: kept.grade ? cloneGrade(kept.grade) : null,
        error: null,
        code: null,
      }
      return step
    }
    return hydrateCoreStep(kept as KeptCoreStep, opened.get(i) ?? null)
  })
}

export function keptPointsOf(points: readonly PracticePoint[]): KeptPoint[] {
  return points.map(({ text, fate }) => ({ text, state: fate }))
}

export function hasCarryPoints(points: readonly PracticePoint[]): boolean {
  return points.some((p) => p.fate === 'open' || p.fate === 'compared')
}

/** Core steps still part of the check (withdrawn ones stay out of totals and points). */
export const activeCoreSteps = (steps: readonly StepState[]): CoreStep[] =>
  steps.filter((s): s is CoreStep => s.kind === 'core' && s.status !== 'withdrawn')

export function summarizePractice(steps: readonly StepState[]): PracticeSummary {
  const core = activeCoreSteps(steps)
  return {
    total: core.length,
    independent: core.filter((s) => s.independent).length,
    helped: core.filter((s) => s.helped).length,
    retried: core.filter((s) => s.solved && !s.helped && !s.independent).length,
    skipped: steps.filter((s) => s.status === 'skipped').length,
    explained: steps.filter((s) => s.kind === 'explain' && s.grade).length,
    addedToReview: core.filter((s) => s.scheduled).length,
    tomorrow: core.filter((s) => s.missed).length,
    holds: core.filter((s) => s.independent && !s.missed).length,
    leftOut: steps.filter((s) => s.status === 'skipped' && !(s.kind === 'core' && s.missed)).length,
  }
}

export function pointsOfPractice(practice: Practice | null, steps: readonly StepState[]): PracticePoint[] {
  const list = practice?.takeaways
  if (!list?.length) return []
  return list.map(({ text, tasks }) => {
    const all = tasks.map((i) => (Number.isInteger(i) ? steps[i] : undefined))
    const linked = all.filter((s): s is CoreStep => s?.kind === 'core' && s.status !== 'withdrawn')
    const fate: PointFate = linked.some((s) => s.missed)
      ? 'tomorrow'
      : linked.some((s) => s.solved || s.session?.view.solved === true)
        ? 'solved'
        : all.some((s) => s?.kind === 'explain' && s.grade)
          ? 'compared'
          : 'open'
    return { text, fate }
  })
}

/** Re-opens every stored core session in a snapshot; returns null if any session fails to open. */
export async function openSnapshotSessions(
  snap: CheckSnapshot,
  open: (sessionId: string) => Promise<SessionOpened | null>,
): Promise<Map<number, SessionOpened> | null> {
  const jobs = snap.steps
    .map((step, i) => (step.kind === 'core' && step.session_id ? { i, id: step.session_id } : null))
    .filter((x): x is { i: number; id: string } => x !== null)
  const results = await Promise.all(jobs.map((j) => open(j.id)))
  const opened = new Map<number, SessionOpened>()
  for (let k = 0; k < jobs.length; k++) {
    if (!results[k]) return null
    opened.set(jobs[k].i, results[k]!)
  }
  return opened
}

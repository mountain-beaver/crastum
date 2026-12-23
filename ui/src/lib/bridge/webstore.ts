// Web adapter of the content port: the offline demo. Every learning transition (session,
// answer, hint, draft, assessment, plan) is computed by atlas-core through the atlas-web
// bindings; this file keeps the learner's data in browser storage with the shapes and
// rules of the native store (docs/storage.md, docs/ui-data.md): typed errors, nothing
// changes on error, idempotent submission by client event, `stale` for an older `seq`,
// `conflict` for another content under a known identity. Snapshots of sessions and runs
// stay opaque strings (64-bit seeds must not pass through JavaScript numbers).
import type * as W from './wire'
import { PortError, hasEvidence, type BackupSource, type ContentPort } from './port'
import { reviewAttemptId } from './sha256'

/** The atlas-web functions this adapter calls (JSON text in, `{ok}`/`{err}` text out). */
export interface CoreBindings {
  packCatalog(): string
  sessionBegin(req: string): string
  sessionOpen(req: string): string
  draftSave(req: string): string
  hintRequest(req: string): string
  solutionOffer(req: string): string
  solutionDecline(req: string): string
  solutionConfirm(req: string): string
  attemptSubmit(req: string): string
  runStart(req: string): string
  runStatus(req: string): string
  runPendingSave(req: string): string
  runAnswer(req: string): string
  runFinish(req: string): string
  planPropose(req: string): string
  planProposePlacement(req: string): string
  planApply(req: string): string
  planUndo(req: string): string
  planCheck(req: string): string
  sessionReceipts(req: string): string
  // Stage 04 (docs/learning.md, "Web API").
  sessionReview(req: string): string
  reviewQueue(req: string): string
  reviewAnswer(req: string): string
  knowledgeMap(req: string): string
  calibration(req: string): string
  planGraph(req: string): string
  mixedCheckStart(req: string): string
  labPack(req: string): string
  labReading(req: string): string
}

/** Browser storage as this adapter uses it (window.localStorage, or a fake in tests). */
export interface KeyValue {
  getItem(key: string): string | null
  setItem(key: string, value: string): void
  removeItem(key: string): void
}

export const STORE_KEY = 'atlas.store'
export const STORE_FORMAT = 'atlas-web-store'
/**
 * Version 2 (stage 04) adds `reviews`, `review_answers` and `evidence`; version 3 (MVP v2)
 * adds `pinned` and `chat_mode` to threads. Older data and backups are read and upgraded.
 */
export const STORE_VERSION = 3
export const BACKUP_FORMAT = 'atlas-web-backup'
/** Largest backup a restore reads, as the native store (32 MiB). */
export const BACKUP_MAX_BYTES = 32 * 1024 * 1024
const MAX_TITLE = 200
const MAX_LABEL = 80
const MAX_TEXT = 64 * 1024
const MAX_DRAFT = 16 * 1024
const MAX_STATE_JSON = 16 * 1024
const MAX_MESSAGES = 10_000
const ID = /^[A-Za-z0-9._-]{1,64}$/
const SKILL = /^[A-Za-z0-9._-]{1,64}\/[A-Za-z0-9._-]{1,64}$/

interface StoredSession {
  thread_id: string
  pack_id: string
  pack_rev: number
  task_id: string
  mode: W.Mode
  seed: number | null
  started_utc: number
  snapshot: string
}

interface StoredRun {
  thread_id: string | null
  /** The pack of a single-pack run; null for a mixed check. */
  pack: [string, number] | null
  /** The packs of a mixed check (its request identity); null for a single-pack run. */
  packs: [string, number][] | null
  kind: W.AssessmentKind
  updated_utc: number
  snapshot: string
}

/** A skill's FSRS memory, as the export keeps it (`reviews`). */
export interface StoredReview {
  skill: string
  memory: W.ReviewState
}

/** Everything the web demo keeps, versioned. */
export interface WebData {
  format: typeof STORE_FORMAT
  version: number
  data_rev: number
  last_saved_utc: number
  threads: W.ThreadSummary[]
  states: Record<string, W.ThreadState>
  messages: W.Message[]
  notes: W.Note[]
  sessions: Record<string, StoredSession>
  runs: Record<string, StoredRun>
  plan: W.PlanBook
  /** Preferences the learner set; unset ones use the defaults. */
  preferences: Partial<W.Preferences>
  /** Review memory per skill (`pack/task`), from lesson attempts and review answers. */
  reviews: StoredReview[]
  /** Review answers by client event. */
  review_answers: Record<string, W.ReviewAnswerRecord>
  /** Reasoning and confidence, by `attempt:<id>` or `run:<id>:<item>` (never graded). */
  evidence: Record<string, W.EvidenceRecord>
}

/** The audit skill cannot be turned off (docs/storage.md), as in the native store. */
const AUDIT = 'audit'
const DEFAULT_PREFS: W.Preferences = { theme: 'dark', grid: true, mode: 'guided', skills_off: [], plan_view: 'list', locale: 'auto' }

function empty(): WebData {
  return {
    format: STORE_FORMAT,
    version: STORE_VERSION,
    data_rev: 0,
    last_saved_utc: 0,
    threads: [],
    states: {},
    messages: [],
    notes: [],
    sessions: {},
    runs: {},
    plan: { revisions: [], active: null },
    preferences: {},
    reviews: [],
    review_answers: {},
    evidence: {},
  }
}

const fail = (code: string, message: string, detail?: unknown, retryable = false) =>
  new PortError({ code, message, retryable, detail })
const invalid = (field: string, reason: string) =>
  fail('invalid', `invalid ${field}: ${reason}`, { error: 'invalid', field, reason })
const notFound = (what: string) => fail('not_found', `${what} not found`, { error: 'not_found', what })
const conflict = (detail: string) => fail('conflict', `conflict: ${detail}`, { error: 'conflict', detail })

function checkId(field: string, s: unknown): string {
  if (typeof s !== 'string' || !ID.test(s)) throw invalid(field, 'must be 1 to 64 letters, digits, dots, dashes or underscores')
  // `__proto__` would set the prototype of an id-keyed map instead of an entry (review 04ui S5).
  if (s === '__proto__') throw invalid(field, 'is a reserved name')
  return s
}

function checkLabel(field: string, s: unknown, max: number): string {
  if (typeof s !== 'string' || !s.trim()) throw invalid(field, 'must not be empty')
  if ([...s].length > max) throw invalid(field, 'is too long')
  // eslint-disable-next-line no-control-regex
  if (/[\u0000-\u001f\u007f-\u009f]/.test(s)) throw invalid(field, 'must not contain control characters')
  return s
}

function checkText(field: string, s: unknown, maxBytes: number): string {
  if (typeof s !== 'string') throw invalid(field, 'must be text')
  if (new TextEncoder().encode(s).length > maxBytes) throw invalid(field, 'is too long')
  // eslint-disable-next-line no-control-regex
  if (/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/.test(s)) throw invalid(field, 'must not contain control characters')
  return s
}

function checkJson(field: string, v: unknown): unknown {
  const text = JSON.stringify(v ?? null)
  if (text.length > MAX_STATE_JSON) throw invalid(field, 'is too large')
  const depth = (x: unknown, d: number): number =>
    d > 8 ? d : x && typeof x === 'object' ? Math.max(d, ...Object.values(x).map((y) => depth(y, d + 1))) : d
  if (depth(v, 0) > 8) throw invalid(field, 'is nested too deeply')
  return JSON.parse(text)
}

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b)

/** The reasoning and confidence of a stored evidence record. */
function evidenceOf(e: W.EvidenceRecord): W.AnswerEvidence {
  const out: W.AnswerEvidence = {}
  if (e.reasoning !== undefined) out.reasoning = e.reasoning
  if (e.confidence !== undefined) out.confidence = e.confidence
  return out
}

/** JSON with object keys sorted: equal values compare equal whatever their key order. */
function canon(v: unknown): string {
  if (Array.isArray(v)) return `[${v.map(canon).join(',')}]`
  if (v && typeof v === 'object')
    return `{${Object.keys(v)
      .sort()
      .map((k) => `${JSON.stringify(k)}:${canon((v as Record<string, unknown>)[k])}`)
      .join(',')}}`
  return JSON.stringify(v ?? null)
}

/** The preference values a learner may set (preferences_update and every restore). */
export function checkPrefs(r: unknown): Partial<W.Preferences> {
  if (!r || typeof r !== 'object' || Array.isArray(r)) throw invalid('preferences', 'must be an object')
  const patch: Partial<W.Preferences> = {}
  for (const [k, v] of Object.entries(r)) {
    if (k === 'theme' && (v === 'dark' || v === 'light' || v === 'auto')) patch.theme = v
    else if (k === 'grid' && typeof v === 'boolean') patch.grid = v
    else if (k === 'mode' && (v === 'guided' || v === 'solo')) patch.mode = v
    else if (k === 'skills_off' && Array.isArray(v) && v.length <= 64 && !v.includes(AUDIT)) patch.skills_off = [...new Set(v.map((x) => checkId('skills_off', x)))].sort()
    else if (k === 'plan_view' && (v === 'list' || v === 'graph')) patch.plan_view = v
    else if (k === 'locale' && (v === 'auto' || v === 'en' || v === 'ru')) patch.locale = v
    else throw invalid(k, 'is not a preference value')
  }
  return patch
}

const DATA_KEYS = ['data_rev', 'last_saved_utc', 'threads', 'states', 'messages', 'notes', 'sessions', 'runs', 'plan', 'preferences', 'reviews', 'review_answers', 'evidence'] as const
const DATA_KEYS_V1 = DATA_KEYS.slice(0, 10)
const THREAD_KEYS_V2 = ['id', 'subject', 'title', 'kind', 'topic', 'created_utc', 'updated_utc', 'archived']
const THREAD_KEYS = [...THREAD_KEYS_V2, 'pinned', 'chat_mode']
const CHAT_MODES = ['explain', 'guided', 'solo']
const STATE_KEYS = ['thread_id', 'session_id', 'note', 'draft', 'scene', 'view', 'seq', 'updated_utc']
const MESSAGE_KEYS = ['id', 'thread_id', 'ordinal', 'kind', 'body', 'attachment', 'status', 'attempt_id', 'created_utc']
const NOTE_KEYS = ['id', 'topic', 'thread_id', 'body', 'updated_utc']
const SESSION_KEYS = ['thread_id', 'pack_id', 'pack_rev', 'task_id', 'mode', 'seed', 'started_utc', 'snapshot']
const RUN_KEYS = ['thread_id', 'pack', 'packs', 'kind', 'updated_utc', 'snapshot']
const RUN_KEYS_V1 = ['thread_id', 'pack', 'kind', 'updated_utc', 'snapshot']
const REVIEW_KEYS = ['skill', 'memory']
const MODES = ['guided', 'solo', 'review', 'exam']
const RUN_KINDS = ['quick_check', 'placement', 'exam', 'review', 'delayed_transfer']

/** A record with exactly these fields (unknown fields are refused, as in the native restore). */
function record(v: unknown, keys: readonly string[], what: string): Record<string, unknown> {
  if (!v || typeof v !== 'object' || Array.isArray(v)) throw invalid(what, 'must be an object')
  const have = Object.keys(v)
  if (have.length !== keys.length || !have.every((k) => keys.includes(k))) throw invalid(what, 'has unknown or missing fields')
  return v as Record<string, unknown>
}

function count(field: string, v: unknown): number {
  if (typeof v !== 'number' || !Number.isSafeInteger(v) || v < 0) throw invalid(field, 'must be a whole number')
  return v
}

function dict(v: unknown, what: string): Record<string, unknown> {
  if (!v || typeof v !== 'object' || Array.isArray(v)) throw invalid(what, 'must be an object')
  return v as Record<string, unknown>
}

/**
 * Checks the whole of the web demo's data with the rules of its write paths, and every core
 * snapshot through atlas-core: a restored file and the data read at start must both pass.
 * Receipts are never taken on trust: each one must equal the receipt the core re-derives
 * from its session. Throws a PortError (`invalid`, or the core's code) on the first failure.
 */
export function validateData(core: CoreBindings, catalog: readonly W.PackSummary[], raw: unknown, cache?: Map<string, unknown>): WebData {
  /** A core check of one snapshot, remembered by its text (snapshots are immutable values). */
  const checked = <T>(kind: string, f: (req: string) => string, snapshot: string): T => {
    const key = `${kind}\n${snapshot}`
    if (cache?.has(key)) return cache.get(key) as T
    const v = bind<T>(f, { snapshot })
    if (cache) {
      if (cache.size > 2000) cache.clear()
      cache.set(key, v)
    }
    return v
  }
  /**
   * A core check of a whole request (the review and evidence history, which grows with the
   * learner): only the last request of each kind is remembered, so the cache never holds
   * more than one copy of the history per kind. A write that leaves it alone hits.
   */
  const checkedReq = (kind: string, f: (req: string) => string, req: unknown) => {
    const text = JSON.stringify(req)
    const key = `last-request\n${kind}`
    if (cache?.get(key) === text) return
    bind(f, req)
    cache?.set(key, text)
  }
  const d = record(raw, DATA_KEYS, 'data')
  count('data_rev', d.data_rev)
  count('last_saved_utc', d.last_saved_utc)
  if (!Array.isArray(d.threads) || !Array.isArray(d.messages) || !Array.isArray(d.notes)) throw invalid('data', 'lists are missing')

  const threads = new Map<string, W.ThreadSummary>()
  for (const v of d.threads) {
    const th = record(v, THREAD_KEYS, 'thread')
    const id = checkId('thread.id', th.id)
    if (threads.has(id)) throw invalid('thread.id', 'is not unique')
    checkLabel('thread.subject', th.subject, MAX_LABEL)
    checkLabel('thread.title', th.title, MAX_TITLE)
    if (th.kind !== 'lesson' && th.kind !== 'own') throw invalid('thread.kind', 'must be lesson or own')
    if (th.kind === 'lesson' || th.topic !== null) checkLabel('thread.topic', th.topic, MAX_LABEL)
    count('thread.created_utc', th.created_utc)
    count('thread.updated_utc', th.updated_utc)
    if (typeof th.archived !== 'boolean') throw invalid('thread.archived', 'must be true or false')
    if (typeof th.pinned !== 'boolean') throw invalid('thread.pinned', 'must be true or false')
    if (!CHAT_MODES.includes(th.chat_mode as string)) throw invalid('thread.chat_mode', 'is not a chat mode')
    threads.set(id, th as unknown as W.ThreadSummary)
  }

  // Sessions: each snapshot opens in the core and is the session its record says it is.
  const receipts = new Map<string, { receipt: unknown; thread: string }>()
  for (const [id, v] of Object.entries(dict(d.sessions, 'sessions'))) {
    checkId('session_id', id)
    const s = record(v, SESSION_KEYS, 'session')
    const thread = checkId('session.thread_id', s.thread_id)
    if (!threads.has(thread)) throw invalid('session.thread_id', 'names no thread')
    if (typeof s.snapshot !== 'string') throw invalid('session.snapshot', 'must be text')
    if (!MODES.includes(s.mode as string)) throw invalid('session.mode', 'is not a mode')
    if (s.seed !== null) count('session.seed', s.seed)
    count('session.started_utc', s.started_utc)
    const view = checked<{ view: W.SessionView }>('open', core.sessionOpen, s.snapshot).view
    if (view.session_id !== id || view.pack.id !== s.pack_id || view.pack.rev !== s.pack_rev || view.task !== s.task_id || view.mode !== s.mode)
      throw invalid('session', 'does not match its snapshot')
    if (!catalog.some((p) => p.id === s.pack_id && p.rev === s.pack_rev)) throw invalid('session.pack_id', 'is not a built-in or lab pack')
    for (const r of checked<{ receipt: W.Receipt }[]>('receipts', core.sessionReceipts, s.snapshot)) {
      receipts.set(r.receipt.attempt_id, { receipt: r.receipt, thread })
    }
  }
  const sessions = d.sessions as Record<string, StoredSession>

  for (const [id, v] of Object.entries(dict(d.states, 'states'))) {
    const st = record(v, STATE_KEYS, 'state')
    if (st.thread_id !== id || !threads.has(id)) throw invalid('state.thread_id', 'names no thread')
    if (st.session_id !== null && sessions[checkId('state.session_id', st.session_id)]?.thread_id !== id)
      throw invalid('state.session_id', 'is not a session of this thread')
    checkText('note', st.note, MAX_TEXT)
    checkText('draft', st.draft, MAX_DRAFT)
    checkJson('scene', st.scene)
    checkJson('view', st.view)
    count('state.seq', st.seq)
    count('state.updated_utc', st.updated_utc)
  }

  const messageIds = new Set<string>()
  const usedAttempts = new Set<string>()
  const ordinals = new Map<string, number>()
  for (const v of d.messages) {
    const m = record(v, MESSAGE_KEYS, 'message')
    const id = m.attempt_id === null ? checkId('message.id', m.id) : (m.id as string)
    if (messageIds.has(id)) throw invalid('message.id', 'is not unique')
    messageIds.add(id)
    const thread = m.thread_id as string
    if (typeof thread !== 'string' || !threads.has(thread)) throw invalid('message.thread_id', 'names no thread')
    const k = (ordinals.get(thread) ?? 0) + 1
    if (m.ordinal !== k || k > MAX_MESSAGES) throw invalid('message.ordinal', 'is out of order')
    ordinals.set(thread, k)
    if (!['learner', 'tutor', 'system'].includes(m.kind as string)) throw invalid('message.kind', 'is not an author')
    if (m.status !== 'complete' && m.status !== 'interrupted') throw invalid('message.status', 'is not a status')
    checkText('message.body', m.body, MAX_TEXT)
    checkJson('message.attachment', m.attachment)
    count('message.created_utc', m.created_utc)
    if (m.attempt_id !== null) {
      // A receipt is only what the core issued for an attempt of a session in this thread.
      const attempt = checkId('message.attempt_id', m.attempt_id)
      const derived = receipts.get(attempt)
      if (!derived || derived.thread !== thread || usedAttempts.has(attempt)) throw invalid('message.attempt_id', 'is not an attempt of this thread')
      if (m.kind !== 'system' || id !== `m-${attempt}` || canon(m.attachment) !== canon(derived.receipt))
        throw invalid('message.attachment', 'is not the receipt of its attempt')
      usedAttempts.add(attempt)
    }
  }

  const noteIds = new Set<string>()
  for (const v of d.notes) {
    const n = record(v, NOTE_KEYS, 'note')
    const id = checkId('note.id', n.id)
    if (noteIds.has(id)) throw invalid('note.id', 'is not unique')
    noteIds.add(id)
    if (n.topic !== null) checkLabel('note.topic', n.topic, MAX_LABEL)
    if (n.thread_id !== null && !threads.has(checkId('note.thread_id', n.thread_id))) throw invalid('note.thread_id', 'names no thread')
    checkText('note.body', n.body, MAX_TEXT)
    count('note.updated_utc', n.updated_utc)
  }

  /** Answered items per run (its cursor): run evidence may only name those. */
  const answered = new Map<string, number>()
  for (const [id, v] of Object.entries(dict(d.runs, 'runs'))) {
    checkId('run_id', id)
    const r = record(v, RUN_KEYS, 'run')
    if (r.thread_id !== null && !threads.has(checkId('run.thread_id', r.thread_id))) throw invalid('run.thread_id', 'names no thread')
    const known = (p: unknown) => Array.isArray(p) && p.length === 2 && catalog.some((x) => x.id === p[0] && x.rev === p[1])
    // A single-pack run names its pack; a mixed check names the packs it mixes.
    if (r.pack === null) {
      if (!Array.isArray(r.packs) || r.packs.length < 1 || r.packs.length > 20 || !r.packs.every(known)) throw invalid('run.packs', 'are not built-in packs')
    } else if (!known(r.pack) || r.packs !== null) throw invalid('run.pack', 'is not a built-in pack')
    if (!RUN_KINDS.includes(r.kind as string)) throw invalid('run.kind', 'is not an assessment kind')
    count('run.updated_utc', r.updated_utc)
    if (typeof r.snapshot !== 'string') throw invalid('run.snapshot', 'must be text')
    const st = checked<{ run_id: string; kind: string; cursor: number }>('run', core.runStatus, r.snapshot)
    if (st.run_id !== id || st.kind !== r.kind) throw invalid('run', 'does not match its snapshot')
    answered.set(id, st.cursor)
  }

  // Stage 04: review memory, review answers and evidence. The core parses every review
  // state and grades every stored review answer again (the stored grade must be the
  // rule's); evidence must name an answer that exists here.
  if (!Array.isArray(d.reviews)) throw invalid('reviews', 'must be a list')
  const skills = new Set<string>()
  for (const v of d.reviews) {
    const r = record(v, REVIEW_KEYS, 'review')
    if (typeof r.skill !== 'string' || !SKILL.test(r.skill)) throw invalid('review.skill', 'must be pack/task')
    if (skills.has(r.skill)) throw invalid('review.skill', 'is not unique')
    skills.add(r.skill)
  }
  const answers = dict(d.review_answers, 'review_answers')
  const attempts = new Set(receipts.keys())
  for (const [event, a] of Object.entries(answers)) {
    checkId('review_answers', event)
    if ((a as W.ReviewAnswerRecord | null)?.client_event !== event) throw invalid('review_answers', 'is not keyed by its client event')
    attempts.add(reviewAttemptId(event))
  }
  checkedReq('reviews', core.reviewQueue, { reviews: d.reviews, review_answers: Object.values(answers), now: d.last_saved_utc })
  const runs = dict(d.runs, 'runs')
  for (const [key, v] of Object.entries(dict(d.evidence, 'evidence'))) {
    const e = v as W.EvidenceRecord | null
    if (!e || typeof e !== 'object') throw invalid('evidence', 'must be an object')
    const own = e.attempt_id !== undefined ? `attempt:${e.attempt_id}` : `run:${e.run_id}:${e.item}`
    if (key !== own) throw invalid('evidence', 'is not keyed by its answer')
    const target = e.attempt_id !== undefined ? attempts.has(e.attempt_id) : typeof e.run_id === 'string' && Object.hasOwn(runs, e.run_id)
    if (!target) throw invalid('evidence', 'names no answer')
    // As the native restore: a run item is an answered one, and the topic is bounded text.
    if (e.attempt_id === undefined && !(Number.isSafeInteger(e.item) && (e.item as number) >= 0 && (e.item as number) < (answered.get(e.run_id as string) ?? 0)))
      throw invalid('evidence', 'names an unanswered item')
    checkLabel('evidence.topic', e.topic, 64)
  }
  checkedReq('evidence', core.calibration, { evidence: Object.values(d.evidence as object) })

  const plan = bind<W.PlanBook>(core.planCheck, { book: d.plan })
  if (canon(plan) !== canon(d.plan)) throw invalid('plan', 'does not match the checked plan')
  const prefs = checkPrefs(d.preferences)
  if (canon(prefs) !== canon(d.preferences)) throw invalid('preferences', 'are not in their stored form')

  return { format: STORE_FORMAT, version: STORE_VERSION, ...(d as Omit<WebData, 'format' | 'version'>) }
}

/**
 * Version 1 data (before stage 04) in the version 2 shape: every run is a single-pack run,
 * there are no review answers or evidence yet, and the review memory of every lesson task
 * whose session ended it is derived from that session by the core (`sessionReview`), as
 * the native store kept it from the start. The result is then checked like any data.
 */
export function upgradeV1(core: CoreBindings, raw: unknown): unknown {
  const d = record(raw, DATA_KEYS_V1, 'data')
  const runs: Record<string, unknown> = {}
  for (const [id, v] of Object.entries(dict(d.runs, 'runs'))) runs[id] = { ...record(v, RUN_KEYS_V1, 'run'), packs: null }
  const sessions = Object.values(dict(d.sessions, 'sessions')) as StoredSession[]
  const memory = new Map<string, W.ReviewState>()
  for (const s of [...sessions].sort((a, b) => a.started_utc - b.started_utc)) {
    if (typeof s?.snapshot !== 'string') throw invalid('session.snapshot', 'must be text')
    const skill = `${s.pack_id}/${s.task_id}`
    const r = bind<{ skill: string; state: W.ReviewState | null }>(core.sessionReview, { snapshot: s.snapshot, state: memory.get(skill) ?? null })
    if (r.state) memory.set(r.skill, r.state)
  }
  return { ...d, runs, reviews: [...memory].map(([skill, m]) => ({ skill, memory: m })), review_answers: {}, evidence: {} }
}

/** Version 2 data in the version 3 shape: no thread is pinned, every chat explains. */
export function upgradeV2(raw: unknown): unknown {
  const d = record(raw, DATA_KEYS, 'data')
  if (!Array.isArray(d.threads)) throw invalid('data', 'lists are missing')
  return { ...d, threads: d.threads.map((t) => ({ ...record(t, THREAD_KEYS_V2, 'thread'), pinned: false, chat_mode: 'explain' })) }
}

/** Data of any known version in today's shape. Only the defined versions: a fraction, zero or a negative number is none. */
function upgraded(core: CoreBindings, version: unknown, raw: unknown): unknown {
  if (version === 1) return upgradeV2(upgradeV1(core, raw))
  if (version === 2) return upgradeV2(raw)
  if (version === STORE_VERSION) return raw
  throw invalid('version', 'is unknown')
}

/** A write that changed nothing: its result is returned and nothing is persisted. */
class Unchanged<T> {
  constructor(readonly value: T) {}
}
const keep = <T>(value: T) => new Unchanged(value)

/** Calls one binding; its `{err}` becomes a PortError with the host's code. */
function bind<T>(f: (req: string) => string, req: unknown): T {
  const out = JSON.parse(f(JSON.stringify(req))) as { ok?: T; err?: W.ErrorPayload }
  if (out.err) throw new PortError(out.err)
  return out.ok as T
}

interface SessionReply {
  snapshot: string
  view: W.SessionView
  task: W.TaskView
}

interface RunReply {
  snapshot: string
  run_id: string
  kind: W.AssessmentKind
  cursor: number
  total: number
  finished: boolean
  current: W.ItemView | null
}

export interface WebPortOptions {
  core: CoreBindings
  storage: KeyValue | null
  now?: () => number
  /** Saves a file for the learner (a download in the browser). */
  download?: (name: string, text: string) => void
  /** Random token source (tests pass a fixed one). */
  token?: () => string
}

/** A web port plus what only the browser demo has: notices about the stored data. */
export interface WebPort extends ContentPort {
  /** Messages for the learner about the stored data at load (moved-aside damaged data). */
  readonly notices: readonly string[]
  /** True when browser storage is not available: changes last for this tab only. */
  readonly sessionOnly: boolean
  /** The pack and core snapshot of a stored session (the local tutor builds its context from it). */
  sessionRef(id: string): { pack_id: string; snapshot: string } | null
}

export function createWebPort(opts: WebPortOptions): WebPort {
  const { core, storage } = opts
  const now = opts.now ?? (() => Date.now())
  const notices: string[] = []
  let refused: PortError | null = null
  const catalog: W.PackSummary[] = bind<W.PackSummary[]>(() => core.packCatalog(), null)
  /** The solids lab pack: not in the catalogue (packList), but its tasks run as sessions. */
  const labSummary: W.PackSummary = bind<W.PackSummary>(core.labPack, {})
  /** Packs a stored session or run may name: the built-ins and the lab. */
  const packs: W.PackSummary[] = [...catalog, labSummary]
  /** Core checks of snapshots already validated (see validateData). */
  const checks = new Map<string, unknown>()
  let data = load()
  let held: W.Proposal | null = null
  let staged: { data: WebData; token: string; rev: number } | null = null

  function load(): WebData {
    if (!storage) return empty()
    let raw: string | null
    try {
      raw = storage.getItem(STORE_KEY)
    } catch {
      return empty()
    }
    if (raw === null) return empty()
    let parsed: unknown
    try {
      parsed = JSON.parse(raw)
    } catch {
      parsed = null
    }
    const d = parsed as Partial<WebData> | null
    if (d && d.format === STORE_FORMAT && typeof d.version === 'number' && d.version > STORE_VERSION) {
      // A newer Atlas wrote this: never touch it (as the native store with a newer schema).
      refused = fail('unsupported_version', 'the stored data is from a newer Crastum', {
        error: 'newer_schema',
        found: d.version,
        supported: STORE_VERSION,
      })
      return empty()
    }
    let checked: WebData | null = null
    if (d && d.format === STORE_FORMAT) {
      try {
        const { format: _f, version: _v, ...rest } = d
        checked = validateData(core, packs, upgraded(core, d.version, rest), checks)
      } catch {
        checked = null
      }
    }
    if (!checked) {
      // Damaged data is kept aside, never silently overwritten, and the demo starts empty.
      try {
        storage.setItem(`${STORE_KEY}.damaged`, raw)
        storage.removeItem(STORE_KEY)
      } catch {
        /* the next successful write replaces it */
      }
      notices.push('corrupt')
      return empty()
    }
    return checked
  }

  /** Applies a change to a copy, persists it, then makes it current. Nothing changes on error. */
  function write<T>(change: (d: WebData) => T | Unchanged<T>): T {
    if (refused) throw refused
    const draft = structuredClone(data) as WebData
    const result = change(draft)
    if (result instanceof Unchanged) return result.value
    draft.data_rev += 1
    draft.last_saved_utc = now()
    // Never persist what load() would move aside: the stored data must pass the same checks.
    try {
      const { format: _f, version: _v, ...rest } = draft
      validateData(core, packs, rest, checks)
    } catch (e) {
      throw fail('invalid', 'the change would leave the stored data inconsistent', {
        error: 'invalid',
        field: 'data',
        reason: e instanceof PortError ? e.message : 'failed validation',
      })
    }
    if (storage) {
      try {
        storage.setItem(STORE_KEY, JSON.stringify(draft))
      } catch (e) {
        const name = (e as { name?: string })?.name ?? ''
        if (name === 'QuotaExceededError' || name === 'NS_ERROR_DOM_QUOTA_REACHED')
          throw fail('storage_full', 'browser storage is full', { error: 'storage_full' }, true)
        throw fail('write_failed', 'the write failed', { error: 'write_failed' }, true)
      }
    }
    data = draft
    return result as T
  }

  function read<T>(f: (d: WebData) => T): T {
    if (refused) throw refused
    return f(data)
  }

  function thread(d: WebData, id: string): W.ThreadSummary {
    const th = d.threads.find((t) => t.id === id)
    if (!th) throw notFound('thread')
    return th
  }

  function touch(d: WebData, id: string, t: number) {
    const th = d.threads.find((x) => x.id === id)
    if (th) th.updated_utc = t
  }

  function pack(id: string, rev: number): W.PackSummary {
    const p = packs.find((x) => x.id === id && x.rev === rev)
    if (!p) throw notFound('pack')
    return p
  }

  function session(d: WebData, id: string): StoredSession {
    checkId('session_id', id)
    const s = d.sessions[id]
    if (!s) throw notFound('session')
    return s
  }

  function opened(s: StoredSession, reply: SessionReply): W.SessionOpened {
    return { thread_id: s.thread_id, view: reply.view, task: reply.task }
  }

  function openSession(s: StoredSession): W.SessionOpened {
    return opened(s, bind<SessionReply>(core.sessionOpen, { snapshot: s.snapshot }))
  }

  function run(d: WebData, id: string): StoredRun {
    checkId('run_id', id)
    const r = d.runs[id]
    if (!r) throw notFound('run')
    return r
  }

  function reviewOf(d: WebData, skill: string): W.ReviewState | null {
    return d.reviews.find((x) => x.skill === skill)?.memory ?? null
  }

  function putReview(d: WebData, skill: string, memory: W.ReviewState) {
    const i = d.reviews.findIndex((x) => x.skill === skill)
    if (i >= 0) d.reviews[i] = { skill, memory }
    else d.reviews.push({ skill, memory })
  }

  /** The history every derivation reads (sessions, review answers, runs). */
  function history(d: WebData, packId?: string) {
    const sessions = Object.values(d.sessions).filter((s) => !packId || s.pack_id === packId)
    return {
      sessions: sessions.map((s) => s.snapshot),
      review_answers: Object.values(d.review_answers).filter((a) => !packId || a.pack[0] === packId),
      runs: Object.values(d.runs).map((r) => (r.pack ? { snapshot: r.snapshot, pack_id: r.pack[0] } : { snapshot: r.snapshot })),
    }
  }

  function status(id: string, r: StoredRun, reply?: RunReply): W.RunStatus {
    const v = reply ?? bind<RunReply>(core.runStatus, { snapshot: r.snapshot })
    return {
      run_id: id,
      thread_id: r.thread_id,
      kind: v.kind,
      cursor: v.cursor,
      total: v.total,
      finished: v.finished,
      current: v.current,
      updated_utc: r.updated_utc,
    }
  }

  function linkSession(d: WebData, threadId: string, sessionId: string, t: number) {
    const st = d.states[threadId]
    if (st) {
      st.session_id = sessionId
      st.updated_utc = t
    } else {
      d.states[threadId] = { thread_id: threadId, session_id: sessionId, note: '', draft: '', scene: null, view: null, seq: 0, updated_utc: t }
    }
  }

  function appendMessage(d: WebData, m: { id: string; thread_id: string; kind: W.MessageKind; body: string; attachment: unknown; status: W.Message['status'] }, attempt: string | null, t: number): W.Message {
    const count = d.messages.filter((x) => x.thread_id === m.thread_id).length
    if (count >= MAX_MESSAGES) throw invalid('messages', 'too many messages in this thread')
    const msg: W.Message = { ...m, ordinal: count + 1, attempt_id: attempt, created_utc: t }
    d.messages.push(msg)
    touch(d, m.thread_id, t)
    return msg
  }

  function inventory(d: WebData): W.Inventory {
    const runs = Object.values(d.runs)
    return {
      threads: d.threads.length,
      thread_states: Object.keys(d.states).length,
      messages: d.messages.length,
      notes: d.notes.length,
      sessions: Object.keys(d.sessions).length,
      // A review answer is an attempt, as in the native store.
      attempts: d.messages.filter((m) => m.attempt_id).length + Object.keys(d.review_answers).length,
      assessment_runs: runs.length,
      open_runs: runs.filter((r) => !bind<RunReply>(core.runStatus, { snapshot: r.snapshot }).finished).length,
      plan_revisions: d.plan.revisions.length,
      preferences: Object.keys(d.preferences).length,
    }
  }

  // ---- backups -------------------------------------------------------------------

  /** Validates a backup's data as a restore must: shapes, limits and every snapshot through the core. */
  function validateBackup(text: string, bytes: number): { data: WebData; exported: number } {
    const bad = (detail: string) => fail('not_backup', `not a valid Crastum backup: ${detail}`, { error: 'not_backup', detail })
    if (bytes > BACKUP_MAX_BYTES) throw bad('too large')
    let file: { format?: unknown; version?: unknown; exported_utc?: unknown; data?: unknown }
    try {
      file = JSON.parse(text)
    } catch {
      throw bad('not JSON')
    }
    if (!file || typeof file !== 'object' || file.format !== BACKUP_FORMAT) throw bad('not a Crastum web backup')
    if (Object.keys(file).some((k) => !['format', 'version', 'exported_utc', 'data'].includes(k))) throw bad('unknown fields')
    if (typeof file.version !== 'number') throw bad('no version')
    if (file.version > STORE_VERSION)
      throw fail('unsupported_version', 'the backup is from a newer Crastum', { error: 'newer_backup', found: file.version, supported: STORE_VERSION })
    let d: WebData
    try {
      d = validateData(core, packs, upgraded(core, file.version, file.data), checks)
    } catch (e) {
      if (e instanceof PortError && e.code === 'unsupported_version') throw e
      throw bad(e instanceof PortError ? e.message : 'a record failed validation')
    }
    return { data: d, exported: typeof file.exported_utc === 'number' ? file.exported_utc : 0 }
  }

  function threadDigest(d: WebData, id: string): string {
    return JSON.stringify([
      d.threads.find((t) => t.id === id),
      d.states[id] ?? null,
      d.messages.filter((m) => m.thread_id === id),
      Object.entries(d.sessions).filter(([, s]) => s.thread_id === id),
    ])
  }

  function compare(here: WebData, incoming: WebData) {
    const skip = blocked(here, incoming)
    const threads = incoming.threads
      .filter((t) => skip.has(t.id) && (!here.threads.some((h) => h.id === t.id) || threadDigest(here, t.id) !== threadDigest(incoming, t.id)))
      .map((t) => t.id)
    const notes = incoming.notes.filter((n) => here.notes.some((h) => h.id === n.id && !same({ ...h, updated_utc: 0 }, { ...n, updated_utc: 0 }))).map((n) => n.id)
    const runs = Object.keys(incoming.runs).filter((id) => here.runs[id] && incoming.runs[id].thread_id === null && !same(here.runs[id], incoming.runs[id]))
    const preferences = (Object.keys(incoming.preferences) as (keyof W.Preferences)[]).filter(
      (k) => k in here.preferences && !same(here.preferences[k], incoming.preferences[k]),
    )
    const plan = here.plan.revisions.length > 0 && incoming.plan.revisions.length > 0 && !same(here.plan, incoming.plan)
    // Stage 04: a review answer under an event both sides hold with another record, and
    // evidence of the same answer with other values (a review answer or run already
    // reported keeps one conflict). Review memory of a skill both hold is never one: each
    // device reviews on its own and the local memory stays (as the native store).
    const review_answers = Object.keys(incoming.review_answers).filter(
      (e) => Object.hasOwn(here.review_answers, e) && canon(here.review_answers[e]) !== canon(incoming.review_answers[e]),
    )
    const reported = new Set(review_answers.map((e) => `attempt:${reviewAttemptId(e)}`))
    const evidence = Object.keys(incoming.evidence).filter(
      (k) =>
        Object.hasOwn(here.evidence, k) &&
        canon(here.evidence[k]) !== canon(incoming.evidence[k]) &&
        !reported.has(k) &&
        !runs.some((r) => k.startsWith(`run:${r}:`)),
    )
    return {
      total: threads.length + notes.length + runs.length + preferences.length + (plan ? 1 : 0) + review_answers.length + evidence.length,
      threads,
      notes,
      runs,
      packs: [],
      preferences,
      plan,
      review_answers,
      evidence,
    }
  }

  /**
   * Incoming threads a merge cannot add whole: a thread id that exists here, or a session,
   * message or run id of the thread that is already used here. They keep the current data
   * and are reported as conflicts; a merge never adds part of a thread.
   */
  function blocked(here: WebData, incoming: WebData): Set<string> {
    const out = new Set<string>()
    const messages = new Set(here.messages.map((m) => m.id))
    for (const th of incoming.threads) {
      const clash =
        here.threads.some((t) => t.id === th.id) ||
        Object.entries(incoming.sessions).some(([id, s]) => s.thread_id === th.id && id in here.sessions) ||
        Object.entries(incoming.runs).some(([id, r]) => r.thread_id === th.id && id in here.runs) ||
        incoming.messages.some((m) => m.thread_id === th.id && messages.has(m.id))
      if (clash) out.add(th.id)
    }
    return out
  }

  function merged(here: WebData, incoming: WebData): WebData {
    const d = structuredClone(here) as WebData
    const skip = blocked(here, incoming)
    for (const th of incoming.threads) {
      if (skip.has(th.id)) continue
      d.threads.push(th)
      if (incoming.states[th.id]) d.states[th.id] = incoming.states[th.id]
      d.messages.push(...incoming.messages.filter((m) => m.thread_id === th.id))
      for (const [id, s] of Object.entries(incoming.sessions)) if (s.thread_id === th.id) d.sessions[id] = s
      for (const [id, r] of Object.entries(incoming.runs)) if (r.thread_id === th.id) d.runs[id] = r
    }
    const known = new Set(d.threads.map((t) => t.id))
    for (const n of incoming.notes)
      if (!d.notes.some((x) => x.id === n.id) && (n.thread_id === null || known.has(n.thread_id))) d.notes.push(n)
    for (const [id, r] of Object.entries(incoming.runs)) if (r.thread_id === null && !d.runs[id]) d.runs[id] = r
    // Stage 04: review answers by event (never replaced), review memory of skills unknown here
    // (a skill on both sides keeps the local memory, as the native merge), and evidence whose
    // answer exists after the merge.
    // Evidence on a review answer follows the backup's answer: one the merge adds, or one
    // equal to the local record. Another answer under the same event keeps its own evidence,
    // so calibration never pairs the backup's confidence with the local result (review 04ui S1).
    const reviewEvidence = new Set<string>()
    for (const [event, a] of Object.entries(incoming.review_answers)) {
      if (!Object.hasOwn(d.review_answers, event)) {
        d.review_answers[event] = a
        reviewEvidence.add(reviewAttemptId(event))
      } else if (canon(d.review_answers[event]) === canon(a)) reviewEvidence.add(reviewAttemptId(event))
    }
    const reviewHere = new Set(Object.keys(here.review_answers).map(reviewAttemptId))
    for (const r of incoming.reviews) if (!d.reviews.some((x) => x.skill === r.skill)) d.reviews.push(r)
    const attempts = new Set(d.messages.flatMap((m) => (m.attempt_id ? [m.attempt_id] : [])))
    for (const event of Object.keys(d.review_answers)) attempts.add(reviewAttemptId(event))
    for (const [key, e] of Object.entries(incoming.evidence)) {
      if (Object.hasOwn(d.evidence, key)) continue
      const target =
        e.attempt_id !== undefined
          ? attempts.has(e.attempt_id) && (!reviewHere.has(e.attempt_id) || reviewEvidence.has(e.attempt_id))
          : typeof e.run_id === 'string' && same(d.runs[e.run_id], incoming.runs[e.run_id])
      if (target) d.evidence[key] = e
    }
    if (d.plan.revisions.length === 0) d.plan = incoming.plan
    for (const [k, v] of Object.entries(incoming.preferences)) if (!(k in d.preferences)) (d.preferences as Record<string, unknown>)[k] = v
    return d
  }

  /** The merge, checked as a whole like any stored data: an inconsistent mix is refused. */
  function checkedMerge(here: WebData, incoming: WebData): WebData {
    const d = merged(here, incoming)
    try {
      const { format: _f, version: _v, ...rest } = d
      validateData(core, packs, rest, checks)
    } catch (e) {
      throw fail('not_backup', 'this backup cannot be merged with the current data', {
        error: 'not_backup',
        detail: e instanceof PortError ? e.message : 'merge failed validation',
      })
    }
    return d
  }

  function diffInventory(a: W.Inventory, b: W.Inventory): W.Inventory {
    const out = { ...a }
    for (const k of Object.keys(out) as (keyof W.Inventory)[]) out[k] = Math.max(0, a[k] - b[k])
    return out
  }

  const makeToken = opts.token ?? (() => Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, '0')).join(''))

  // ---- the port ------------------------------------------------------------------

  return {
    host: 'web',
    notices,
    sessionOnly: storage === null,
    sessionRef: (id) => {
      const s = Object.hasOwn(data.sessions, id) ? data.sessions[id] : undefined
      return s ? { pack_id: s.pack_id, snapshot: s.snapshot } : null
    },

    packList: async () => structuredClone(catalog),

    storeStatus: async () =>
      read((d) => ({ schema_version: STORE_VERSION, supported_version: STORE_VERSION, data_rev: d.data_rev, last_saved_utc: d.last_saved_utc, inventory: inventory(d) })),

    threadList: async (r = {}) =>
      read((d) =>
        d.threads
          .filter((t) => r.include_archived || !t.archived)
          .sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.updated_utc - a.updated_utc || a.id.localeCompare(b.id))
          .map((t) => ({ ...t })),
      ),

    threadCreate: async (r) => {
      checkId('thread.id', r.id)
      checkLabel('thread.subject', r.subject, MAX_LABEL)
      checkLabel('thread.title', r.title, MAX_TITLE)
      if (r.kind !== 'lesson' && r.kind !== 'own') throw invalid('thread.kind', 'must be lesson or own')
      if (r.kind === 'lesson' && !r.topic) throw invalid('thread.topic', 'a lesson names its topic')
      if (r.topic != null) checkLabel('thread.topic', r.topic, MAX_LABEL)
      const t = now()
      return write((d) => {
        const old = d.threads.find((x) => x.id === r.id)
        if (old) {
          if (old.subject === r.subject && old.title === r.title && old.kind === r.kind && old.topic === (r.topic ?? null)) return keep({ ...old })
          throw conflict('another thread has this identifier')
        }
        const th: W.ThreadSummary = { id: r.id, subject: r.subject, title: r.title, kind: r.kind, topic: r.topic ?? null, created_utc: t, updated_utc: t, archived: false, pinned: false, chat_mode: 'explain' }
        d.threads.push(th)
        return { ...th }
      })
    },

    threadOpen: async (r) => {
      checkId('thread_id', r.thread_id)
      return read((d) => {
        const th = thread(d, r.thread_id)
        const state = d.states[th.id] ?? null
        let sess: W.SessionOpened | null = null
        let sessionError: string | null = null
        if (state?.session_id) {
          try {
            sess = openSession(session(d, state.session_id))
          } catch (e) {
            sessionError = e instanceof PortError ? e.code : 'corrupt'
          }
        }
        const runs: W.RunStatus[] = []
        const runErrors: string[] = []
        for (const [id, rr] of Object.entries(d.runs).filter(([, x]) => x.thread_id === th.id).sort((a, b) => b[1].updated_utc - a[1].updated_utc)) {
          try {
            runs.push(status(id, rr))
          } catch {
            runErrors.push(id)
          }
        }
        return {
          thread: { ...th },
          state: state ? structuredClone(state) : null,
          messages: structuredClone(d.messages.filter((m) => m.thread_id === th.id)),
          session: sess,
          session_error: sessionError,
          runs,
          run_errors: runErrors,
        }
      })
    },

    threadRename: async (r) => {
      checkId('thread_id', r.thread_id)
      checkLabel('title', r.title, MAX_TITLE)
      const t = now()
      return write((d) => {
        const th = thread(d, r.thread_id)
        if (th.title === r.title) return keep({ ...th })
        th.title = r.title
        th.updated_utc = t
        return { ...th }
      })
    },

    threadArchive: async (r) => {
      checkId('thread_id', r.thread_id)
      return write((d) => {
        const th = thread(d, r.thread_id)
        if (th.archived === r.archived) return keep({ ...th })
        th.archived = r.archived
        return { ...th }
      })
    },

    threadDelete: async (r) => {
      checkId('thread_id', r.thread_id)
      return write((d) => {
        const id = thread(d, r.thread_id).id
        // As the native store: what the thread owns goes, library notes and review memory stay.
        const gone = new Set(d.messages.flatMap((m) => (m.thread_id === id && m.attempt_id ? [`attempt:${m.attempt_id}`] : [])))
        for (const [run, x] of Object.entries(d.runs)) {
          if (x.thread_id !== id) continue
          delete d.runs[run]
          for (const [key, e] of Object.entries(d.evidence)) if (e.run_id === run) gone.add(key)
        }
        for (const key of gone) delete d.evidence[key]
        for (const [session, s] of Object.entries(d.sessions)) if (s.thread_id === id) delete d.sessions[session]
        delete d.states[id]
        d.messages = d.messages.filter((m) => m.thread_id !== id)
        for (const n of d.notes) if (n.thread_id === id) n.thread_id = null
        d.threads = d.threads.filter((t) => t.id !== id)
      })
    },

    threadPin: async (r) => {
      checkId('thread_id', r.thread_id)
      if (typeof r.pinned !== 'boolean') throw invalid('pinned', 'must be true or false')
      return write((d) => {
        const th = thread(d, r.thread_id)
        if (th.pinned === r.pinned) return keep({ ...th })
        th.pinned = r.pinned
        return { ...th }
      })
    },

    threadSetMode: async (r) => {
      checkId('thread_id', r.thread_id)
      if (!CHAT_MODES.includes(r.mode)) throw invalid('mode', 'is not a chat mode')
      return write((d) => {
        const th = thread(d, r.thread_id)
        if (th.chat_mode === r.mode) return keep({ ...th })
        th.chat_mode = r.mode
        return { ...th }
      })
    },

    threadStateSave: async (r) => {
      checkId('thread_id', r.thread_id)
      checkText('note', r.note, MAX_TEXT)
      checkText('draft', r.draft, MAX_DRAFT)
      const scene = checkJson('scene', r.scene)
      const view = checkJson('view', r.view)
      if (!Number.isSafeInteger(r.seq) || r.seq < 0) throw invalid('seq', 'must be a whole number')
      const t = now()
      return write((d) => {
        thread(d, r.thread_id)
        const old = d.states[r.thread_id]
        if (old && r.seq <= old.seq) throw fail('stale', `a newer version is stored (sequence ${old.seq})`, { error: 'stale', current: old.seq })
        const st: W.ThreadState = { thread_id: r.thread_id, session_id: old?.session_id ?? null, note: r.note, draft: r.draft, scene, view, seq: r.seq, updated_utc: t }
        d.states[r.thread_id] = st
        touch(d, r.thread_id, t)
        return structuredClone(st)
      })
    },

    messageAppend: async (r) => {
      checkId('id', r.id)
      checkId('thread_id', r.thread_id)
      if (!['learner', 'tutor', 'system'].includes(r.kind)) throw invalid('kind', 'unknown author')
      if (r.status !== 'complete' && r.status !== 'interrupted') throw invalid('status', 'unknown status')
      checkText('body', r.body, MAX_TEXT)
      const attachment = r.attachment === undefined ? null : checkJson('attachment', r.attachment)
      const t = now()
      return write((d) => {
        thread(d, r.thread_id)
        const old = d.messages.find((m) => m.id === r.id)
        if (old) {
          if (old.thread_id === r.thread_id && old.kind === r.kind && old.body === r.body && same(old.attachment, attachment) && old.status === r.status)
            return keep(structuredClone(old))
          throw conflict('another message has this identifier')
        }
        return structuredClone(appendMessage(d, { id: r.id, thread_id: r.thread_id, kind: r.kind, body: r.body, attachment, status: r.status }, null, t))
      })
    },

    noteList: async () => read((d) => [...d.notes].sort((a, b) => b.updated_utc - a.updated_utc || a.id.localeCompare(b.id)).map((n) => ({ ...n }))),

    noteSave: async (r) => {
      checkId('note.id', r.id)
      checkText('note.body', r.body, MAX_TEXT)
      if (r.topic != null) checkLabel('note.topic', r.topic, MAX_LABEL)
      if (r.thread_id != null) checkId('note.thread_id', r.thread_id)
      const t = now()
      return write((d) => {
        if (r.thread_id != null) thread(d, r.thread_id)
        const note: W.Note = { id: r.id, topic: r.topic ?? null, thread_id: r.thread_id ?? null, body: r.body, updated_utc: t }
        const i = d.notes.findIndex((n) => n.id === r.id)
        if (i >= 0) {
          const old = d.notes[i]
          if (old.topic === note.topic && old.thread_id === note.thread_id && old.body === note.body) return keep({ ...old })
          d.notes[i] = note
        } else d.notes.push(note)
        return { ...note }
      })
    },

    noteDelete: async (r) => {
      checkId('note_id', r.note_id)
      write((d) => {
        const i = d.notes.findIndex((n) => n.id === r.note_id)
        if (i < 0) throw notFound('note')
        d.notes.splice(i, 1)
      })
    },

    preferencesGet: async () => read((d) => ({ ...DEFAULT_PREFS, ...structuredClone(d.preferences) })),

    preferencesUpdate: async (r) => {
      const patch = checkPrefs(r)
      return write((d) => {
        const before = { ...DEFAULT_PREFS, ...d.preferences }
        const changed = Object.entries(patch).some(([k, v]) => !same((d.preferences as Record<string, unknown>)[k], v))
        if (!changed) return keep(before)
        Object.assign(d.preferences, patch)
        return { ...DEFAULT_PREFS, ...structuredClone(d.preferences) }
      })
    },

    sessionBegin: async (r) => {
      checkId('thread_id', r.thread_id)
      checkId('session_id', r.session_id)
      checkId('task_id', r.task_id)
      pack(r.pack_id, r.pack_rev)
      const t = now()
      return write((d) => {
        thread(d, r.thread_id)
        const old = d.sessions[r.session_id]
        if (old) {
          const sameRequest = old.thread_id === r.thread_id && old.pack_id === r.pack_id && old.pack_rev === r.pack_rev && old.task_id === r.task_id && old.mode === r.mode && old.seed === (r.seed ?? null)
          if (!sameRequest) throw conflict('another session has this identifier')
          const result = openSession(old)
          if (d.states[r.thread_id]?.session_id === r.session_id) return keep(result)
          linkSession(d, r.thread_id, r.session_id, t)
          touch(d, r.thread_id, t)
          return result
        }
        const reply = bind<SessionReply>(core.sessionBegin, { session_id: r.session_id, pack_id: r.pack_id, pack_rev: r.pack_rev, task_id: r.task_id, mode: r.mode, seed: r.seed ?? null })
        const s: StoredSession = { thread_id: r.thread_id, pack_id: r.pack_id, pack_rev: r.pack_rev, task_id: r.task_id, mode: r.mode, seed: r.seed ?? null, started_utc: t, snapshot: reply.snapshot }
        d.sessions[r.session_id] = s
        linkSession(d, r.thread_id, r.session_id, t)
        touch(d, r.thread_id, t)
        return opened(s, reply)
      })
    },

    sessionOpen: async (r) => read((d) => openSession(session(d, r.session_id))),

    draftSave: async (r) => {
      const t = now()
      return write((d) => {
        const s = session(d, r.session_id)
        const reply = bind<SessionReply>(core.draftSave, { snapshot: s.snapshot, seq: r.seq, scene: r.scene })
        s.snapshot = reply.snapshot
        touch(d, s.thread_id, t)
        return r.seq
      })
    },

    hintRequest: async (r) => {
      checkId('client_event', r.client_event)
      const t = now()
      return write((d) => {
        const s = session(d, r.session_id)
        const reply = bind<SessionReply & { hint: W.HintContent; level: W.HintLevel; replayed: boolean }>(core.hintRequest, {
          snapshot: s.snapshot,
          client_event: r.client_event,
          now: t,
        })
        s.snapshot = reply.snapshot
        touch(d, s.thread_id, t)
        return { level: reply.level, content: reply.hint, replayed: reply.replayed }
      })
    },

    // The solution is offered, then confirmed once (HLP-9, HLP-10): the offer and its withdrawal
    // only move the session's snapshot, the confirmation is the record of the solution.
    solutionOffer: async (r) => {
      const t = now()
      return write((d) => {
        const s = session(d, r.session_id)
        const reply = bind<SessionReply>(core.solutionOffer, { snapshot: s.snapshot })
        if (reply.snapshot === s.snapshot) return keep(opened(s, reply))
        s.snapshot = reply.snapshot
        touch(d, s.thread_id, t)
        return opened(s, reply)
      })
    },

    solutionDecline: async (r) => {
      const t = now()
      return write((d) => {
        const s = session(d, r.session_id)
        const reply = bind<SessionReply>(core.solutionDecline, { snapshot: s.snapshot })
        if (reply.snapshot === s.snapshot) return keep(opened(s, reply))
        s.snapshot = reply.snapshot
        touch(d, s.thread_id, t)
        return opened(s, reply)
      })
    },

    solutionConfirm: async (r) => {
      checkId('client_event', r.client_event)
      const t = now()
      return write((d) => {
        const s = session(d, r.session_id)
        const reply = bind<SessionReply & { hint: W.HintContent; level: W.HintLevel; replayed: boolean }>(core.solutionConfirm, {
          snapshot: s.snapshot,
          client_event: r.client_event,
          now: t,
        })
        const help: W.Help = { level: reply.level, content: reply.hint, replayed: reply.replayed }
        // A replay (a retried delivery, a second confirmation) records nothing.
        if (reply.replayed) return keep(help)
        s.snapshot = reply.snapshot
        touch(d, s.thread_id, t)
        return help
      })
    },

    attemptSubmit: async (r) => {
      checkId('client_event', r.client_event)
      const t = now()
      return write((d) => {
        const s = session(d, r.session_id)
        // A retried event must carry the evidence it was first recorded with (D-62).
        const earlier = d.messages.find((m) => {
          const rc = m.attachment as W.Receipt | null
          return m.attempt_id !== null && rc?.session_id === r.session_id && rc?.client_event === r.client_event
        })
        const recorded = earlier ? d.evidence[`attempt:${earlier.attempt_id}`] : undefined
        const reply = bind<SessionReply & W.SubmitOutcome & { attempt_id: string; evidence?: W.EvidenceRecord }>(core.attemptSubmit, {
          snapshot: s.snapshot,
          client_event: r.client_event,
          answer: r.answer,
          now: t,
          ...(hasEvidence(r.evidence) ? { evidence: r.evidence } : {}),
          ...(recorded ? { recorded_evidence: evidenceOf(recorded) } : {}),
        })
        const outcome: W.SubmitOutcome = { receipt: reply.receipt, replayed: reply.replayed, next: reply.next }
        // A replay (a retried delivery, a double click) records nothing.
        if (reply.replayed) return keep(outcome)
        s.snapshot = reply.snapshot
        appendMessage(d, { id: `m-${reply.attempt_id}`, thread_id: s.thread_id, kind: 'system', body: '', attachment: reply.receipt, status: 'complete' }, reply.attempt_id, t)
        if (reply.evidence) d.evidence[`attempt:${reply.attempt_id}`] = reply.evidence
        // The last attempt of a task moves its review memory (the native store's rule).
        const skill = `${s.pack_id}/${s.task_id}`
        const mem = bind<{ skill: string; state: W.ReviewState | null }>(core.sessionReview, { snapshot: s.snapshot, state: reviewOf(d, skill) })
        if (mem.state) putReview(d, mem.skill, mem.state)
        return outcome
      })
    },

    runStart: async (r) => {
      checkId('run_id', r.run_id)
      if (r.thread_id != null) checkId('thread_id', r.thread_id)
      pack(r.pack_id, r.pack_rev)
      const t = now()
      return write((d) => {
        if (r.thread_id != null) thread(d, r.thread_id)
        const reply = bind<RunReply>(core.runStart, { run_id: r.run_id, kind: r.kind, pack_id: r.pack_id, pack_rev: r.pack_rev, now: t })
        const old = d.runs[r.run_id]
        if (old) {
          const sameRun = old.thread_id === (r.thread_id ?? null) && old.pack?.[0] === r.pack_id && old.pack?.[1] === r.pack_rev && old.kind === r.kind
          if (!sameRun) throw conflict('another assessment run has this identifier')
          return keep(status(r.run_id, old))
        }
        const stored: StoredRun = { thread_id: r.thread_id ?? null, pack: [r.pack_id, r.pack_rev], packs: null, kind: r.kind, updated_utc: t, snapshot: reply.snapshot }
        d.runs[r.run_id] = stored
        if (r.thread_id != null) touch(d, r.thread_id, t)
        return status(r.run_id, stored, reply)
      })
    },

    runStatus: async (r) => read((d) => status(r.run_id, run(d, r.run_id))),

    runsOpen: async () =>
      read((d) =>
        Object.entries(d.runs)
          .map(([id, rr]) => status(id, rr))
          .filter((s) => !s.finished)
          .sort((a, b) => b.updated_utc - a.updated_utc || a.run_id.localeCompare(b.run_id)),
      ),

    runPendingSave: async (r) => {
      const t = now()
      return write((d) => {
        const rr = run(d, r.run_id)
        const reply = bind<RunReply>(core.runPendingSave, { snapshot: rr.snapshot, text: r.text })
        rr.snapshot = reply.snapshot
        rr.updated_utc = t
        return status(r.run_id, rr, reply)
      })
    },

    runAnswer: async (r) => {
      const t = now()
      return write((d) => {
        const rr = run(d, r.run_id)
        const reply = bind<RunReply & { evidence?: W.EvidenceRecord }>(core.runAnswer, {
          snapshot: rr.snapshot,
          answer: r.answer,
          now: t,
          ...(hasEvidence(r.evidence) ? { evidence: r.evidence } : {}),
          ...(rr.pack ? { pack_id: rr.pack[0] } : {}),
        })
        rr.snapshot = reply.snapshot
        rr.updated_utc = t
        const e = reply.evidence
        if (e) d.evidence[`run:${e.run_id}:${e.item}`] = e
        return status(r.run_id, rr, reply)
      })
    },

    runFinish: async (r) => {
      const t = now()
      // Already scored (start-up reads every finished run's result): a read, no copy of the store.
      const done = read((d) => {
        const rr = run(d, r.run_id)
        const st = bind<RunReply>(core.runStatus, { snapshot: rr.snapshot })
        return st.finished ? bind<{ snapshot: string; result: W.AssessmentResult }>(core.runFinish, { snapshot: rr.snapshot, now: t }).result : null
      })
      if (done) return done
      return write((d) => {
        const rr = run(d, r.run_id)
        const before = bind<RunReply>(core.runStatus, { snapshot: rr.snapshot })
        const reply = bind<{ snapshot: string; result: W.AssessmentResult }>(core.runFinish, { snapshot: rr.snapshot, now: t })
        if (before.finished) return keep(reply.result)
        rr.snapshot = reply.snapshot
        rr.updated_utc = t
        return reply.result
      })
    },

    planGet: async () => read((d) => structuredClone(d.plan)),

    planPropose: async (r) => {
      const p = read((d) => bind<W.Proposal>(core.planPropose, { book: d.plan, goal: r.goal, constraints: r.constraints, nodes: r.nodes }))
      held = p
      return structuredClone(p)
    },

    planProposePlacement: async (r) => {
      const p = read((d) => bind<W.Proposal>(core.planProposePlacement, { book: d.plan, passed: r.passed }))
      held = p
      return structuredClone(p)
    },

    planApply: async (r) => {
      const proposal = held
      if (!proposal) throw notFound('plan proposal')
      held = null
      try {
        return write((d) => {
          const reply = bind<{ book: W.PlanBook; rev: number }>(core.planApply, { book: d.plan, proposal, completed: r.completed ?? [] })
          d.plan = reply.book
          return reply.rev
        })
      } catch (e) {
        // Keep it for a retry after a transient failure (as the native host).
        if (e instanceof PortError && e.retryable) held = proposal
        throw e
      }
    },

    planUndo: async () =>
      write((d) => {
        const reply = bind<{ book: W.PlanBook; rev: number }>(core.planUndo, { book: d.plan })
        d.plan = reply.book
        return reply.rev
      }),

    backupExport: async () => {
      const text = read((d) => {
        const { format: _f, version: _v, ...rest } = d
        return JSON.stringify({ format: BACKUP_FORMAT, version: STORE_VERSION, exported_utc: now(), data: rest })
      })
      const bytes = new TextEncoder().encode(text).length
      if (bytes > BACKUP_MAX_BYTES)
        throw fail('too_large', `the backup would be ${bytes} bytes; the limit is ${BACKUP_MAX_BYTES}`, { error: 'too_large', bytes, limit: BACKUP_MAX_BYTES })
      const date = new Date(now()).toISOString().slice(0, 10)
      const name = `crastum-backup-${date}.json`
      opts.download?.(name, text)
      return { file_name: name, bytes }
    },

    threadExportMarkdown: async () => {
      throw fail('unavailable', 'Markdown export needs the desktop app', { error: 'unavailable' })
    },

    backupPreview: async (source?: BackupSource) => {
      if (!source) return null
      const { data: incoming, exported } = validateBackup(source.text, source.bytes)
      return read((d) => {
        const current = inventory(d)
        const inc = inventory(incoming)
        const after = inventory(checkedMerge(d, incoming))
        const token = makeToken()
        staged = { data: incoming, token, rev: d.data_rev }
        return {
          token,
          exported_utc: exported,
          schema: STORE_VERSION,
          current,
          incoming: inc,
          merge_adds: diffInventory(after, current),
          conflicts: compare(d, incoming),
          new_packs: [],
          replaced_packs: [],
        }
      })
    },

    backupRestore: async (r) => {
      const st = staged
      if (!st || st.token !== r.token) throw notFound('staged backup')
      if (st.rev !== data.data_rev) throw conflict('the data changed after the preview; preview the backup again')
      if (r.mode !== 'keep' && r.mode !== 'merge' && r.mode !== 'replace') throw invalid('mode', 'must be keep, merge or replace')
      if (r.mode === 'keep') {
        staged = null
        return { mode: 'keep', changed: false, safety_copy: null, inventory: read(inventory) }
      }
      const next = r.mode === 'replace' ? structuredClone(st.data) : checkedMerge(data, st.data)
      if (r.mode === 'merge' && same(next, data)) {
        staged = null
        return { mode: 'merge', changed: false, safety_copy: null, inventory: read(inventory) }
      }
      write((d) => {
        const keep = { data_rev: d.data_rev, last_saved_utc: d.last_saved_utc }
        Object.assign(d, empty(), next, { format: STORE_FORMAT, version: STORE_VERSION }, keep)
      })
      staged = null
      return { mode: r.mode, changed: true, safety_copy: null, inventory: read(inventory) }
    },

    backupDiscard: async () => {
      staged = null
    },

    // ---- stage 04 ------------------------------------------------------------------

    reviewQueue: async (r = {}) =>
      read((d) => {
        const { sessions, review_answers } = history(d)
        return bind<W.ReviewQueue>(core.reviewQueue, {
          reviews: d.reviews,
          sessions,
          review_answers,
          ...(r.limit !== undefined ? { limit: r.limit } : {}),
          ...(r.day_start_utc !== undefined ? { day_start_utc: r.day_start_utc } : {}),
          now: now(),
        })
      }),

    reviewAnswer: async (r) => {
      checkId('client_event', r.client_event)
      const t = now()
      return write((d) => {
        const old = Object.hasOwn(d.review_answers, r.client_event) ? d.review_answers[r.client_event] : undefined
        const oldEvidence = old ? d.evidence[`attempt:${reviewAttemptId(r.client_event)}`] : undefined
        const skill = `${r.pack_id}/${r.task_id}`
        type Reply = { receipt: W.ReviewReceipt; replayed: boolean; skill: string; state: W.ReviewState | null; record: W.ReviewAnswerRecord; evidence: W.EvidenceRecord | null }
        const reply = bind<Reply>(core.reviewAnswer, {
          pack_id: r.pack_id,
          pack_rev: r.pack_rev,
          task_id: r.task_id,
          kind: r.kind,
          client_event: r.client_event,
          answer: r.answer,
          ...(hasEvidence(r.evidence) ? { evidence: r.evidence } : {}),
          state: reviewOf(d, skill),
          ...(old ? { recorded: { record: old, ...(oldEvidence ? { evidence: evidenceOf(oldEvidence) } : {}) } } : {}),
          now: t,
        })
        const outcome: W.ReviewAnswerOutcome = { receipt: reply.receipt, replayed: reply.replayed }
        if (reply.replayed) return keep(outcome)
        d.review_answers[r.client_event] = reply.record
        if (reply.state) putReview(d, reply.skill, reply.state)
        if (reply.evidence) d.evidence[`attempt:${reply.evidence.attempt_id}`] = reply.evidence
        return outcome
      })
    },

    calibration: async () =>
      read((d) => bind<W.TopicCalibration[]>(core.calibration, { evidence: Object.values(d.evidence), ...history(d) })),

    knowledgeMap: async (r) =>
      read((d) => {
        const { sessions, review_answers } = history(d, r.pack_id)
        // A mixed check may hold items of this pack: every run goes along.
        return bind<W.KnowledgeMap>(core.knowledgeMap, { pack_id: r.pack_id, pack_rev: r.pack_rev, sessions, review_answers, runs: history(d).runs })
      }),

    planGraph: async (r) => read((d) => bind<W.PlanGraph>(core.planGraph, { book: d.plan, done: r.done ?? [] })),

    mixedCheckStart: async (r) => {
      checkId('run_id', r.run_id)
      if (r.thread_id != null) checkId('thread_id', r.thread_id)
      const list: [string, number][] = r.packs.map((p) => [pack(p.pack_id, p.pack_rev).id, p.pack_rev])
      const t = now()
      return write((d) => {
        if (r.thread_id != null) thread(d, r.thread_id)
        const old = d.runs[r.run_id]
        if (old) {
          const sameRun = old.thread_id === (r.thread_id ?? null) && old.pack === null && same(old.packs, list) && old.kind === r.kind
          if (!sameRun) throw conflict('another assessment run has this identifier')
          return keep(status(r.run_id, old))
        }
        const reply = bind<RunReply>(core.mixedCheckStart, {
          run_id: r.run_id,
          kind: r.kind,
          packs: r.packs,
          ...(r.per_pack !== undefined ? { per_pack: r.per_pack } : {}),
          ...(r.seed !== undefined ? { seed: r.seed } : {}),
          now: t,
        })
        const stored: StoredRun = { thread_id: r.thread_id ?? null, pack: null, packs: list, kind: r.kind, updated_utc: t, snapshot: reply.snapshot }
        d.runs[r.run_id] = stored
        if (r.thread_id != null) touch(d, r.thread_id, t)
        return status(r.run_id, stored, reply)
      })
    },

    labPack: async () => structuredClone(labSummary),

    labReading: async (r) => bind<W.LabReading>(core.labReading, r),
  }
}

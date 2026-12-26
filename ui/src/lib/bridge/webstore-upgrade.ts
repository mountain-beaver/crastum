// Older web data and backups in today's shape (webstore.ts checks the result like any data).
import { bind, dict, invalid, record } from './webstore-checks'
import { STORE_VERSION, type CoreBindings, type StoredSession } from './webstore'
import type * as W from './wire'

export const DATA_KEYS_V3 = ['data_rev', 'last_saved_utc', 'threads', 'states', 'messages', 'notes', 'sessions', 'runs', 'plan', 'preferences', 'reviews', 'review_answers', 'evidence'] as const
export const DATA_KEYS_V4 = [...DATA_KEYS_V3, 'folders', 'goals'] as const
const DATA_KEYS_V1 = DATA_KEYS_V3.slice(0, 10)
export const THREAD_KEYS_V2 = ['id', 'subject', 'title', 'kind', 'topic', 'created_utc', 'updated_utc', 'archived']
const RUN_KEYS_V1 = ['thread_id', 'pack', 'kind', 'updated_utc', 'snapshot']

/** The core's answer to what a session writes to the review memory. */
export interface SessionMemory {
  skill: string
  state: W.ReviewState | null
  counted: boolean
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
    const r = bind<SessionMemory>(core.sessionReview, { snapshot: s.snapshot, state: memory.get(skill) ?? null })
    // A miss in an open session moved nothing then, and does not now.
    if (r.state && !r.counted) memory.set(r.skill, r.state)
  }
  return { ...d, runs, reviews: [...memory].map(([skill, m]) => ({ skill, memory: m })), review_answers: {}, evidence: {} }
}

/** Version 2 data in the version 3 shape: no thread is pinned, every chat explains. */
export function upgradeV2(raw: unknown): unknown {
  const d = record(raw, DATA_KEYS_V3, 'data')
  if (!Array.isArray(d.threads)) throw invalid('data', 'lists are missing')
  return { ...d, threads: d.threads.map((t) => ({ ...record(t, THREAD_KEYS_V2, 'thread'), pinned: false, chat_mode: 'explain' })) }
}

/** Version 3 data in the version 4 shape: no folder and no goal yet. */
export function upgradeV3(raw: unknown): unknown {
  return { ...record(raw, DATA_KEYS_V3, 'data'), folders: [], goals: [] }
}

/** Version 4 and 5 data in the version 6 shape: every task is in the review. */
export function upgradeV5(raw: unknown): unknown {
  return { ...record(raw, DATA_KEYS_V4, 'data'), task_marks: [] }
}

/** Data of any known version in today's shape. Only the defined versions: a fraction, zero or a negative number is none. */
export function upgraded(core: CoreBindings, version: unknown, raw: unknown): unknown {
  if (version === 1) return upgradeV5(upgradeV3(upgradeV2(upgradeV1(core, raw))))
  if (version === 2) return upgradeV5(upgradeV3(upgradeV2(raw)))
  if (version === 3) return upgradeV5(upgradeV3(raw))
  if (version === 4 || version === 5) return upgradeV5(raw)
  if (version === STORE_VERSION) return raw
  throw invalid('version', 'is unknown')
}

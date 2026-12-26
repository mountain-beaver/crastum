// The checks the web store's write paths and restores share, and the one way it calls the core.
import { PortError } from './port'
import type * as W from './wire'

const ID = /^[A-Za-z0-9._-]{1,64}$/

export const fail = (code: string, message: string, detail?: unknown, retryable = false) =>
  new PortError({ code, message, retryable, detail })
export const invalid = (field: string, reason: string) =>
  fail('invalid', `invalid ${field}: ${reason}`, { error: 'invalid', field, reason })
export const notFound = (what: string) => fail('not_found', `${what} not found`, { error: 'not_found', what })
export const conflict = (detail: string) => fail('conflict', `conflict: ${detail}`, { error: 'conflict', detail })

export function checkId(field: string, s: unknown): string {
  if (typeof s !== 'string' || !ID.test(s)) throw invalid(field, 'must be 1 to 64 letters, digits, dots, dashes or underscores')
  // `__proto__` would set the prototype of an id-keyed map instead of an entry (review 04ui S5).
  if (s === '__proto__') throw invalid(field, 'is a reserved name')
  return s
}

export function checkLabel(field: string, s: unknown, max: number): string {
  if (typeof s !== 'string' || !s.trim()) throw invalid(field, 'must not be empty')
  if ([...s].length > max) throw invalid(field, 'is too long')
  // eslint-disable-next-line no-control-regex
  if (/[\u0000-\u001f\u007f-\u009f]/.test(s)) throw invalid(field, 'must not contain control characters')
  return s
}

export function checkText(field: string, s: unknown, maxBytes: number): string {
  if (typeof s !== 'string') throw invalid(field, 'must be text')
  if (new TextEncoder().encode(s).length > maxBytes) throw invalid(field, 'is too long')
  // eslint-disable-next-line no-control-regex
  if (/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/.test(s)) throw invalid(field, 'must not contain control characters')
  return s
}

/** A record with exactly these fields (unknown fields are refused, as in the native restore). */
export function record(v: unknown, keys: readonly string[], what: string): Record<string, unknown> {
  if (!v || typeof v !== 'object' || Array.isArray(v)) throw invalid(what, 'must be an object')
  const have = Object.keys(v)
  if (have.length !== keys.length || !have.every((k) => keys.includes(k))) throw invalid(what, 'has unknown or missing fields')
  return v as Record<string, unknown>
}

export function count(field: string, v: unknown): number {
  if (typeof v !== 'number' || !Number.isSafeInteger(v) || v < 0) throw invalid(field, 'must be a whole number')
  return v
}

export function dict(v: unknown, what: string): Record<string, unknown> {
  if (!v || typeof v !== 'object' || Array.isArray(v)) throw invalid(what, 'must be an object')
  return v as Record<string, unknown>
}

/** Calls one binding; its `{err}` becomes a PortError with the host's code. */
export function bind<T>(f: (req: string) => string, req: unknown): T {
  const out = JSON.parse(f(JSON.stringify(req))) as { ok?: T; err?: W.ErrorPayload }
  if (out.err) throw new PortError(out.err)
  return out.ok as T
}

export interface ThreadRules {
  keys: readonly string[]
  modes: readonly string[]
  maxTitle: number
  maxLabel: number
}

/** The stored topics by id. `folder_id` is there only once a topic has been placed. */
export function checkThreads(list: readonly unknown[], rules: ThreadRules): Map<string, W.ThreadSummary> {
  const threads = new Map<string, W.ThreadSummary>()
  for (const v of list) {
    const placed = !!v && typeof v === 'object' && Object.hasOwn(v, 'folder_id')
    const th = record(v, placed ? [...rules.keys, 'folder_id'] : rules.keys, 'thread')
    const id = checkId('thread.id', th.id)
    if (threads.has(id)) throw invalid('thread.id', 'is not unique')
    checkLabel('thread.subject', th.subject, rules.maxLabel)
    checkLabel('thread.title', th.title, rules.maxTitle)
    if (th.kind !== 'lesson' && th.kind !== 'own') throw invalid('thread.kind', 'must be lesson or own')
    if (th.kind === 'lesson' || th.topic !== null) checkLabel('thread.topic', th.topic, rules.maxLabel)
    count('thread.created_utc', th.created_utc)
    count('thread.updated_utc', th.updated_utc)
    if (typeof th.archived !== 'boolean') throw invalid('thread.archived', 'must be true or false')
    if (typeof th.pinned !== 'boolean') throw invalid('thread.pinned', 'must be true or false')
    if (!rules.modes.includes(th.chat_mode as string)) throw invalid('thread.chat_mode', 'is not a chat mode')
    threads.set(id, th as unknown as W.ThreadSummary)
  }
  return threads
}

// Identifiers the UI gives the learner's records (no imports: safe during module start-up).
import type { Mode } from '../bridge/wire'

/** Built-in topics in catalogue order; each has the pack `atlas.<topic>` and the thread `t-<topic>`. */
export const BUILTIN_TOPICS = ['sine', 'parabola', 'slope', 'harmonic', 'ohm', 'binary-search', 'powers-of-two'] as const
export type BuiltinTopic = (typeof BUILTIN_TOPICS)[number]

export const packIdOf = (topic: string) => `atlas.${topic}`
export const threadIdOf = (topic: string) => `t-${topic}`
/** One session per task and mode in a topic thread: `s-<topic>.<task>.<mode>`. */
export const sessionIdOf = (topic: string, task: string, mode: Mode) => `s-${topic}.${task}.${mode}`
/** The task of a session made by `sessionIdOf`. */
export const taskOfSession = (id: string) => id.split('.')[1] ?? ''

/** Longest store identifier (atlas-core `MAX_ID_LEN`). */
export const MAX_ID = 64

/** 16 hex digits of two FNV-1a passes over `s` (a short, stable fingerprint, not a secret). */
export function fingerprint(s: string): string {
  let a = 0x811c9dc5
  let b = 0x01000193 ^ 0x5bd1e995
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i)
    a = Math.imul(a ^ c, 0x01000193)
    b = Math.imul(b ^ c, 0x01000193) ^ (b >>> 15)
  }
  return (a >>> 0).toString(16).padStart(8, '0') + (b >>> 0).toString(16).padStart(8, '0')
}

const readable = (s: string) => s.replace(/[^A-Za-z0-9_-]/g, '')

/**
 * The session of one task of a generated pack in one mode: `s-g<hash>.<mode>.<task>`, at
 * most 64 characters of the store's identifier alphabet. The hash covers pack, revision, task
 * and mode, so a long task ID that is cut for reading never makes two sessions one.
 */
export function generatedSessionId(packId: string, rev: number, taskId: string, mode: Mode): string {
  const head = `s-g${fingerprint(`${packId}\u0000${rev}\u0000${taskId}\u0000${mode}`)}.${mode}`
  const task = readable(taskId).slice(0, MAX_ID - head.length - 1)
  return task ? `${head}.${task}` : head
}

/** A placement run of a generated pack: `r-g<hash>-<time>`, unique per start. */
export function generatedRunId(packId: string, rev: number, now = Date.now()): string {
  return `r-g${fingerprint(`${packId}\u0000${rev}`)}-${now.toString(36)}`
}

/** A fresh own-topic ID (`u-` + time + random). */
export function newTopicId(): string {
  return `u-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`
}

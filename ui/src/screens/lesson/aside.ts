// Per-topic aside persistence (`check`, `answer`, `points`) through PlacesPort.
// Failures are silent: the app works as before without toasts or console noise.
import type { AsideKey, PlacesPort } from '../../lib/bridge/places'
import type { SessionOpened, SessionView } from '../../lib/bridge/wire'
import type { AnswerDraft } from '../../lib/data/answer'
import { places } from '../../lib/data/places.svelte'
import type { PracticeFlow } from './practice.svelte'
import {
  CHECK_VERSION,
  cloneDraft,
  isEmptyDraft,
  normalizeDraft,
  parseCheckSnapshot,
  parseDraft,
  type CheckSnapshot,
} from './practice-kept'
import type { LessonThread } from './state.svelte'

export const ASIDE_DELAY_MS = 400
const ANSWER_VERSION = 1

export interface KeptAnswer {
  v: 1
  pack_id: string
  pack_rev: number
  task_id: string
  session_id: string
  draft: AnswerDraft
}

interface PendingWrite {
  timer: ReturnType<typeof setTimeout>
  run: () => Promise<unknown>
}

const pending = new Map<string, PendingWrite>()
const lastCheckJson = new Map<string, string>()
const checkSeq = new Map<string, number>()
const answerSeq = new Map<string, number>()
let checkLoaded = new WeakSet<LessonThread>()
let answerLoaded = new WeakMap<LessonThread, string>()

const timerKey = (key: 'check' | 'answer', threadId: string) => `${key}:${threadId}`
const isRecord = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v)

/** Reads an aside value silently; missing port or error yields null. */
export async function asideGet(threadId: string, key: AsideKey, port: PlacesPort | null = places.port): Promise<unknown> {
  if (!port) return null
  try {
    return await port.threadAsideGet({ thread_id: threadId, key })
  } catch {
    return null
  }
}

/** Writes an aside value silently; returns true only when the store accepted it. */
export async function asidePut(threadId: string, key: AsideKey, value: unknown, port: PlacesPort | null = places.port): Promise<boolean> {
  if (!port) return false
  try {
    await port.threadAsidePut({ thread_id: threadId, key, value })
    return true
  } catch {
    return false
  }
}

function scheduleWrite(threadId: string, key: 'check' | 'answer', run: () => Promise<unknown>, delay = ASIDE_DELAY_MS) {
  const k = timerKey(key, threadId)
  const prev = pending.get(k)
  if (prev) clearTimeout(prev.timer)
  const timer = setTimeout(() => {
    pending.delete(k)
    void run()
  }, delay)
  pending.set(k, { timer, run })
}

function cancelWrite(threadId: string, key: 'check' | 'answer') {
  const k = timerKey(key, threadId)
  const prev = pending.get(k)
  if (!prev) return
  clearTimeout(prev.timer)
  pending.delete(k)
}

/** Flushes pending debounced `check` and `answer` writes for this thread immediately. */
export function flushAside(threadId: string) {
  for (const key of ['check', 'answer'] as const) {
    const k = timerKey(key, threadId)
    const entry = pending.get(k)
    if (!entry) continue
    clearTimeout(entry.timer)
    pending.delete(k)
    void entry.run()
  }
}

// ---------------------------------------------------------------- check aside

export function saveCheckAside(threadId: string, snap: CheckSnapshot, port: PlacesPort | null = places.port) {
  const json = JSON.stringify(snap)
  // Back to what is stored: a write of the state between them is not wanted any more.
  if (lastCheckJson.get(threadId) === json) return cancelWrite(threadId, 'check')
  scheduleWrite(threadId, 'check', async () => {
    const ok = await asidePut(threadId, 'check', snap, port ?? places.port)
    if (ok) lastCheckJson.set(threadId, json)
  })
}

export function eraseCheckAside(threadId: string, port: PlacesPort | null = places.port) {
  cancelWrite(threadId, 'check')
  lastCheckJson.delete(threadId)
  void asidePut(threadId, 'check', null, port ?? places.port)
}

/** Reactive watcher for LessonPage: schedules a debounced save when an open or summary check changes. */
export function watchCheckAside(th: LessonThread, port: PlacesPort | null = places.port) {
  const flow = th.practice
  if (!flow) return
  const snap = flow.snapshot()
  if (snap) saveCheckAside(th.id, snap, port)
}

/**
 * Restores a topic's open or summary check once from local storage.
 * Guards against fast topic switches and against a check started while the read was in flight.
 */
export async function restoreCheckAside(
  th: LessonThread,
  isCurrent: () => boolean,
  makeFlow: (threadId: string) => PracticeFlow,
  port: PlacesPort | null = places.port,
): Promise<boolean> {
  if (!port || checkLoaded.has(th)) return false
  if (th.practice && th.practice.phase !== 'idle') {
    checkLoaded.add(th)
    return false
  }
  const seq = (checkSeq.get(th.id) ?? 0) + 1
  checkSeq.set(th.id, seq)
  const raw = await asideGet(th.id, 'check', port)
  if (!isCurrent() || checkSeq.get(th.id) !== seq) return false
  if (th.practice && th.practice.phase !== 'idle') {
    checkLoaded.add(th)
    return false
  }
  if (raw == null) {
    checkLoaded.add(th)
    return false
  }
  const snap = parseCheckSnapshot(raw)
  if (!snap) {
    checkLoaded.add(th)
    return false
  }
  const flow = makeFlow(th.id)
  const ok = await flow.restore(snap)
  if (!isCurrent() || checkSeq.get(th.id) !== seq) return false
  if (th.practice && th.practice.phase !== 'idle') {
    checkLoaded.add(th)
    return false
  }
  checkLoaded.add(th)
  if (!ok) return false
  lastCheckJson.set(th.id, JSON.stringify(snap))
  th.practice = flow
  return true
}

// ---------------------------------------------------------------- answer aside (Question.svelte)

/** Strict check of stored lesson answer draft: wrong version or shape returns null, never throws. */
export function parseKeptAnswer(raw: unknown): KeptAnswer | null {
  try {
    if (!isRecord(raw) || raw.v !== ANSWER_VERSION) return null
    if (typeof raw.pack_id !== 'string' || !raw.pack_id) return null
    if (typeof raw.pack_rev !== 'number' || !Number.isSafeInteger(raw.pack_rev) || raw.pack_rev < 0) return null
    if (typeof raw.task_id !== 'string' || !raw.task_id) return null
    if (typeof raw.session_id !== 'string' || !raw.session_id) return null
    const draft = parseDraft(raw.draft)
    if (!draft) return null
    return { v: ANSWER_VERSION, pack_id: raw.pack_id, pack_rev: raw.pack_rev, task_id: raw.task_id, session_id: raw.session_id, draft }
  } catch {
    return null
  }
}

function sameTask(kept: KeptAnswer, view: SessionView): boolean {
  return kept.pack_id === view.pack.id && kept.pack_rev === view.pack.rev && kept.task_id === view.task && kept.session_id === view.session_id
}

function bumpAnswer(threadId: string): number {
  const next = (answerSeq.get(threadId) ?? 0) + 1
  answerSeq.set(threadId, next)
  return next
}

/** Schedules a debounced save of the lesson task's typed/picked answer (never scene, confidence, or reasoning). */
export function saveAnswerAside(th: LessonThread, port: PlacesPort | null = places.port) {
  const view = th.session?.view
  if (!view || view.input.kind === 'scene' || th.solved || view.phase === 'done') return
  bumpAnswer(th.id)
  const value: KeptAnswer | null = isEmptyDraft(view.input, th.answer)
    ? null
    : {
        v: ANSWER_VERSION,
        pack_id: view.pack.id,
        pack_rev: view.pack.rev,
        task_id: view.task,
        session_id: view.session_id,
        draft: cloneDraft(th.answer),
      }
  scheduleWrite(th.id, 'answer', () => asidePut(th.id, 'answer', value, port ?? places.port))
}

/** Erases any saved lesson answer draft immediately (after submit or solution confirm). */
export function eraseAnswerAside(threadId: string, port: PlacesPort | null = places.port) {
  bumpAnswer(threadId)
  cancelWrite(threadId, 'answer')
  void asidePut(threadId, 'answer', null, port ?? places.port)
}

/**
 * Restores a lesson task's unsubmitted answer draft when it matches the open unsolved task.
 * Erases stale or solved drafts; leaves scene tasks untouched.
 */
export async function restoreAnswerAside(
  th: LessonThread,
  session: SessionOpened,
  isCurrent: () => boolean = () => true,
  port: PlacesPort | null = places.port,
): Promise<boolean> {
  const view = session.view
  if (!port || view.input.kind === 'scene') return false
  if (answerLoaded.get(th) === view.session_id) return false
  const seq = bumpAnswer(th.id)
  const raw = await asideGet(th.id, 'answer', port)
  if (!isCurrent() || answerSeq.get(th.id) !== seq || th.session?.view.session_id !== view.session_id) return false
  answerLoaded.set(th, view.session_id)
  if (raw == null) return false
  const kept = parseKeptAnswer(raw)
  if (!kept || !sameTask(kept, view) || th.solved || view.solved === true || view.phase === 'done') {
    void asidePut(th.id, 'answer', null, port)
    return false
  }
  th.answer = normalizeDraft(view.input, kept.draft)
  return true
}

/** Resets module timers and caches between unit tests. */
export function resetAsideState() {
  for (const entry of pending.values()) clearTimeout(entry.timer)
  pending.clear()
  lastCheckJson.clear()
  checkSeq.clear()
  answerSeq.clear()
  checkLoaded = new WeakSet()
  answerLoaded = new WeakMap()
}

export { CHECK_VERSION }

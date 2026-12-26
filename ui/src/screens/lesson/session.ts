// The lesson's tasks through atlas-core: which task is in progress, beginning it, submitting
// an answer once (idempotent), hints, and saving the explorer, the composer draft and the
// note. Correctness is only ever read from the core's receipts.
import { sessionRev } from '../../lib/data/session-rev'
import type { Topic } from '../../lib/demo'
import type { Answer, ChatMode, Mode, SceneKind, SceneState, Note, TaskView, ThreadDetail } from '../../lib/bridge/wire'
import { buildAnswer, emptyDraft } from '../../lib/data/answer'
import { emptyEvidence, evidenceOf, submissionKey } from '../../lib/data/evidence'
import { newEventId } from '../../lib/data/submit'
import { data, packIdOf, sessionIdOf, taskOfSession, threadIdOf } from '../../lib/data/app.svelte'
import { errorMessage, expressionMessage, notAsked } from '../../lib/data/errors'
import { toPortError } from '../../lib/bridge/port'
import { t } from '../../lib/i18n'
import { eraseAnswerAside, flushAside, restoreAnswerAside } from './aside'
import { savedDraft } from './queue'
import { chatOf, type LessonThread } from './state.svelte'

/** Core scene of each topic's explorer: the slider is its main parameter (docs/ui-data.md). */
const EXPLORER: Record<string, { kind: SceneKind; values: (v: number, s: number) => number[] }> = {
  sine: { kind: 'unit_circle', values: (v) => [v] },
  parabola: { kind: 'vertex_form', values: (h, k) => [2, h, k] },
  slope: { kind: 'line', values: (m, b) => [Math.round(m * 2), b] },
  harmonic: { kind: 'harmonic', values: (v) => [v] },
  ohm: { kind: 'ohm', values: (v) => [v] },
  'binary-search': { kind: 'halving', values: (v) => [v] },
  'powers-of-two': { kind: 'powers_of_two', values: (v) => [v] },
}

/** Name and range of the explorer's second parameter, where the topic has one. */
export const SHIFT: Record<string, { symbol: string; min: number; max: number }> = {
  parabola: { symbol: 'k', min: -3, max: 3 },
  slope: { symbol: 'b', min: -3, max: 3 },
}

/** The explorer's state as a core scene (what a scene task submits). */
export function explorerScene(th: LessonThread): SceneState | null {
  const e = th.topic ? EXPLORER[th.topic] : undefined
  return e ? { kind: e.kind, values: e.values(Math.round(th.value * 2) / 2, th.shift) } : null
}

const mode = (th: LessonThread): Mode => (th.solo ? 'solo' : 'guided')

function tasksOf(topic: Topic): TaskView[] {
  return data.pack(topic.id)?.tasks ?? []
}

/** The task to work on: the open session's, else the first one not yet solved, else the last. */
function currentTask(topic: Topic, detail: ThreadDetail): string | null {
  const tasks = tasksOf(topic)
  const solved = data.solvedTasks(topic.id)
  const open = detail.session
  if (open && !open.view.solved) return open.view.task
  return tasks.find((x) => !solved.has(x.id))?.id ?? open?.view.task ?? tasks.at(-1)?.id ?? null
}

function applyError(th: LessonThread, e: unknown) {
  th.error = () => expressionMessage(e) ?? errorMessage(e).body
}

/** Reads the thread from the store (creating it on first visit) and opens its task. */
export async function loadLesson(th: LessonThread, topic: Topic) {
  th.error = null
  try {
    const detail = await data.topicThread(topic.id, topic.title, topic.subject)
    const st = detail.state
    const scene = st?.scene as { param?: unknown; shift?: unknown } | null
    if (scene && typeof scene.param === 'number') th.value = scene.param
    if (scene && typeof scene.shift === 'number') th.shift = scene.shift
    if (st?.draft && !th.draft && !th.queued) th.draft = st.draft
    useChat(th, detail)
    loadNote(th)
    // The thread keeps its mode. Settings' "Solo" is for a lesson that was not started yet, and a
    // solo task left open goes on as one.
    const open = detail.session?.view
    const started = detail.messages.length > 0
    if (open && open.mode === 'solo' && open.phase !== 'done') th.mode = 'solo'
    else th.mode = !started && data.prefs.mode === 'solo' ? 'solo' : detail.thread.chat_mode
    const task = currentTask(topic, detail)
    if (task) {
      if (detail.session && detail.session.view.task === task) useSession(th, detail.session)
      else await beginTask(th, topic, task)
    }
  } catch (e) {
    applyError(th, e)
  }
  th.loaded = true
}

/** Reads the thread again after a failed load (the Retry of the lesson's error line). */
export async function retryLesson(th: LessonThread, topic: Topic) {
  if (th.busy) return
  th.busy = true
  try {
    await loadLesson(th, topic)
  } finally {
    th.busy = false
  }
}

/** Loads an own topic's state (draft and note only: it has no tasks yet). */
export async function loadOwn(th: LessonThread) {
  loadNote(th)
  const d = await data.call(() => data.refresh(th.id), { quiet: true })
  if (d?.state?.draft && !th.draft && !th.queued) th.draft = d.state.draft
  if (d) {
    useChat(th, d)
    th.mode = d.thread.chat_mode
  }
  th.loaded = true
}

/** The stored conversation, read once per window (messages sent here since stay as they are). */
function useChat(th: LessonThread, detail: ThreadDetail) {
  if (th.chatLoaded) return
  th.chatLoaded = true
  const stored = chatOf(detail.messages)
  const ids = new Set(stored.map((m) => m.id))
  th.messages = [...stored, ...th.messages.filter((m) => !ids.has(m.id))]
}

function useSession(th: LessonThread, s: NonNullable<ThreadDetail['session']>) {
  th.answer = emptyDraft(s.view.input)
  th.tried = data
    .receipts(th.topic ?? '')
    .filter((r) => r.receipt.session_id === s.view.session_id)
    .map((r) => ({ receipt: r.receipt, answer: null }))
  // Help that was recorded is shown again from the record (a reload, a reply that was lost).
  th.hint = s.view.solved ? null : (s.view.help.findLast((h) => h.content.kind !== 'solution' && h.content.kind !== 'answer')?.content ?? null)
  // The same session again (retry, reopen): a hint request on its way keeps its event.
  if (th.session?.view.session_id !== s.view.session_id) {
    th.hintEvent = null
    th.solutionEvent = null
  }
  th.unchanged = false
  th.near = null
  th.next = null
  th.evidence = emptyEvidence()
  // Re-adopting the same session (retry, reopen) keeps what was graded in it.
  if (th.session?.view.session_id !== s.view.session_id) th.gate.reset()
  th.session = s
  void restoreAnswerAside(th, s)
}

/** Begins (or reopens: the call is idempotent) the session of one task in the current mode. */
export async function beginTask(th: LessonThread, topic: Topic, task: string) {
  const pack = data.pack(topic.id)
  if (!pack) return
  th.error = null
  th.busy = true
  try {
    const id = sessionIdOf(topic.id, task, mode(th))
    const rev = await sessionRev(id, pack.rev)
    const opened = await data.attempt((p) =>
      p.sessionBegin({
        thread_id: threadIdOf(topic.id),
        session_id: id,
        pack_id: packIdOf(topic.id),
        pack_rev: rev,
        task_id: task,
        mode: mode(th),
      }),
    )
    useSession(th, opened)
  } catch (e) {
    applyError(th, e)
  } finally {
    th.busy = false
  }
}

/** The mode changed in the composer: it is kept on the thread, and an unsolved task continues in a session of it. */
export async function changeMode(th: LessonThread, topic: Topic | undefined, next: ChatMode) {
  if (th.mode === next) return
  th.mode = next
  await data.call(() => data.setThreadMode(th.id, next))
  const s = th.session
  // A generated lesson opens its own task again (GeneratedLesson follows `solo`).
  if (topic && s && !th.solved && s.view.phase !== 'done' && s.view.mode !== mode(th)) await beginTask(th, topic, s.view.task)
}

/** Sends the answer in the controls (or the explorer's scene). A second click while it is on its way does nothing. */
export async function submit(th: LessonThread, topic: Topic, given?: Answer) {
  const s = th.session
  // A task that ended (solved, or its solution was shown) takes no more answers.
  if (!s || th.solved || s.view.phase === 'done') return
  let answer = given
  if (!answer) {
    const built = buildAnswer(s.view.input, th.answer, explorerScene(th))
    if (!built.ok) {
      th.unchanged = false
      const { error } = built
      th.error = () => t(error)
      return
    }
    answer = built.answer
  }
  // The same unchanged answer was graded already: say so instead of sending nothing silently.
  if (th.gate.graded(submissionKey(answer, undefined))) {
    th.unchanged = true
    return
  }
  th.error = null
  th.unchanged = false
  th.near = null
  th.busy = true
  try {
    // Reasoning and confidence go with the answer (never graded); a retry carries the same.
    const evidence = evidenceOf(th.evidence)
    const out = await th.gate.run(submissionKey(answer, evidence), (event) =>
      data.attempt((p) => p.attemptSubmit({ session_id: s.view.session_id, client_event: event, answer, evidence })),
      submissionKey(answer, undefined),
    )
    if (!out) return
    if (s.view.input.kind !== 'scene') eraseAnswerAside(th.id)
    th.evidence = emptyEvidence()
    if (!th.tried.some((x) => x.receipt.attempt_id === out.receipt.attempt_id)) {
      th.tried = [...th.tried, { receipt: out.receipt, answer }]
    }
    th.next = out.next
    th.hint = out.receipt.solved ? null : th.hint
    const detail = await data.refresh(threadIdOf(topic.id))
    if (detail.session?.view.session_id === s.view.session_id) th.session = detail.session
  } catch (e) {
    const why = notAsked(e)
    if (why) th.near = why
    else applyError(th, e)
  } finally {
    th.busy = false
  }
}

/** Whether a hint request would give a level now: one below the solution is next. */
export function hintAvailable(th: LessonThread): boolean {
  const next = th.session?.view.next_hint ?? null
  return next !== null && next !== 'worked_example'
}

/**
 * Asks the core for the next level of help and shows it (guided mode only; the core refuses
 * otherwise). The core decides the level and records it first. One click is one event: a
 * second click while it is on its way does nothing. When the call fails the event is kept, so
 * the next click repeats the same request and a hint that was recorded but whose reply was
 * lost is read back instead of a second level being taken.
 */
export async function requestHint(th: LessonThread) {
  const s = th.session
  if (!s || th.hintBusy) return
  const id = s.view.session_id
  const event = (th.hintEvent ??= newEventId())
  th.hintBusy = true
  try {
    const help = await data.attempt((p) => p.hintRequest({ session_id: id, client_event: event }))
    if (th.hintEvent === event) th.hintEvent = null
    if (th.session?.view.session_id !== id) return
    th.hint = help.content
    th.error = null
  } catch (e) {
    // A refusal of the core is final for this event: only a failed delivery is repeated.
    if (!toPortError(e).retryable && th.hintEvent === event) th.hintEvent = null
    if (th.session?.view.session_id === id) applyError(th, e)
  } finally {
    th.hintBusy = false
  }
  // The view says which level is next; a failure to read it leaves the shown hint as it is.
  await refreshSession(th, id)
}

/** Reads the session again after a help call: the view says which level is next and what is shown. */
async function refreshSession(th: LessonThread, id: string) {
  const opened = await data.call((p) => p.sessionOpen({ session_id: id }), { quiet: true })
  if (opened && th.session?.view.session_id === id && opened.view.attempts >= th.session.view.attempts) th.session = opened
}

/**
 * The learner asked for the solution (HLP-9): the core waits for one confirmation and nothing is
 * shown or counted yet. The view then says `solution_offered`, also after a reload.
 */
export async function offerSolution(th: LessonThread) {
  const s = th.session
  if (!s || th.hintBusy) return
  const id = s.view.session_id
  th.hintBusy = true
  try {
    const opened = await data.attempt((p) => p.solutionOffer({ session_id: id }))
    if (th.session?.view.session_id === id) {
      th.session = opened
      th.error = null
    }
  } catch (e) {
    if (th.session?.view.session_id === id) applyError(th, e)
  } finally {
    th.hintBusy = false
  }
}

/** The learner kept trying: the offer is withdrawn and nothing is recorded. */
export async function declineSolution(th: LessonThread) {
  const s = th.session
  if (!s || th.hintBusy) return
  const id = s.view.session_id
  th.hintBusy = true
  try {
    const opened = await data.attempt((p) => p.solutionDecline({ session_id: id }))
    if (th.session?.view.session_id === id) {
      th.session = opened
      th.error = null
    }
  } catch (e) {
    if (th.session?.view.session_id === id) applyError(th, e)
  } finally {
    th.hintBusy = false
  }
}

/**
 * The one confirmation of the offered solution: the core records it and the task is finished
 * (`solution_viewed`). One click is one event, kept after a failed delivery as `requestHint` does,
 * so a solution that was recorded but whose reply was lost is read back, not taken twice.
 */
export async function confirmSolution(th: LessonThread) {
  const s = th.session
  if (!s || th.hintBusy) return
  const id = s.view.session_id
  const event = (th.solutionEvent ??= newEventId())
  th.hintBusy = true
  try {
    await data.attempt((p) => p.solutionConfirm({ session_id: id, client_event: event }))
    if (th.solutionEvent === event) th.solutionEvent = null
    if (th.session?.view.session_id === id) th.error = null
    if (s.view.input.kind !== 'scene') eraseAnswerAside(th.id)
  } catch (e) {
    // A refusal of the core is final for this event: only a failed delivery is repeated.
    if (!toPortError(e).retryable && th.solutionEvent === event) th.solutionEvent = null
    if (th.session?.view.session_id === id) applyError(th, e)
  } finally {
    th.hintBusy = false
  }
  await refreshSession(th, id)
}

/** The task after the solved one: the core's `next`, else the first unsolved task. */
export function nextTask(th: LessonThread, topic: Topic): TaskView | null {
  const tasks = tasksOf(topic)
  const solved = data.solvedTasks(topic.id)
  const id = th.next ?? tasks.find((x) => !solved.has(x.id) && x.id !== th.session?.view.task)?.id
  return tasks.find((x) => x.id === id) ?? null
}

/** Task number of the one in progress, 1-based, and the number of tasks. */
export function taskPosition(th: LessonThread, topic: Topic): { n: number; total: number } | null {
  const tasks = tasksOf(topic)
  const i = tasks.findIndex((x) => x.id === th.session?.view.task)
  return i < 0 ? null : { n: i + 1, total: tasks.length }
}

/** The task view (with its scene and table) of the session in progress. */
export function taskView(th: LessonThread): TaskView | null {
  return th.session?.task ?? null
}

export { taskOfSession }

// ---------------------------------------------------------------- saving the thread's working state

const timers = new Map<string, ReturnType<typeof setTimeout>>()

function later(key: string, ms: number, f: () => Promise<unknown>) {
  clearTimeout(timers.get(key))
  timers.set(
    key,
    setTimeout(() => {
      timers.delete(key)
      void f()
    }, ms),
  )
}

/** Saves the explorer and the composer draft a moment after the last change. */
export function saveWorkingState(th: LessonThread) {
  if (!th.loaded) return
  const scene = th.topic ? { param: th.value, shift: th.shift } : null
  const draft = savedDraft(th)
  const st = data.details[th.id]?.state
  const unchanged = st
    ? JSON.stringify(st.scene ?? null) === JSON.stringify(scene) && st.draft === draft
    : draft === '' && (!scene || (scene.param === th.start && scene.shift === 0))
  if (unchanged) {
    clearTimeout(timers.get(`state:${th.id}`))
    timers.delete(`state:${th.id}`)
    return
  }
  later(`state:${th.id}`, 400, () => data.call(() => data.saveThreadState(th.id, { scene, draft })))
}

/** Saves the thread's current draft right away, superseding any earlier write in flight. */
export function saveDraftNow(th: LessonThread) {
  if (!th.loaded) return
  clearTimeout(timers.get(`state:${th.id}`))
  timers.delete(`state:${th.id}`)
  const scene = th.topic ? { param: th.value, shift: th.shift } : null
  void data.call(() => data.saveThreadState(th.id, { scene, draft: savedDraft(th) }))
}

/** Saves the thread's note (the Library lists it) a moment after the last change. */
export function saveNote(th: LessonThread) {
  if (!th.loaded) return
  later(`note:${th.id}`, 400, () => data.call(() => storeNote(th)))
}

function loadNote(th: LessonThread) {
  const stored = data.noteOf(th.id)?.body
  if (stored !== undefined) th.notes = th.noteBase = stored
}

/** The stored note changed: it is shown unless something is typed and not saved yet. */
export function takeNote(th: LessonThread) {
  if (th.notes === th.noteBase) th.notes = th.noteBase = data.noteOf(th.id)?.body ?? ''
}

/**
 * Writes the note as it is now. The host keeps a text that came from another computer beside
 * it and returns both: they are shown unless the learner typed on meanwhile (the next save
 * then brings them).
 */
export function storeNote(th: LessonThread): Promise<{ note: Note | null }> {
  const run = th.noteSaving
    .catch(() => undefined)
    .then(async () => {
      const body = th.notes
      const note = await data.saveNote(th.id, th.topic, body, th.noteBase)
      const stored = note?.body ?? ''
      if (th.notes === body && stored) th.notes = stored
      th.noteBase = th.notes === stored ? stored : body.trim() ? body : ''
      return { note }
    })
  th.noteSaving = run
  return run
}

/** Drops a note save that waits: a newer text is about to be written. */
export function dropNoteSave(th: LessonThread) {
  clearTimeout(timers.get(`note:${th.id}`))
  timers.delete(`note:${th.id}`)
}

/** Saves now what is waiting (leaving the thread, closing the Notes sheet). */
export function flush(th: LessonThread) {
  for (const key of [`state:${th.id}`, `note:${th.id}`]) {
    if (!timers.has(key)) continue
    clearTimeout(timers.get(key))
    timers.delete(key)
    if (key.startsWith('note:')) void data.call(() => storeNote(th))
    else void data.call(() => data.saveThreadState(th.id, { scene: th.topic ? { param: th.value, shift: th.shift } : null, draft: savedDraft(th) }))
  }
  flushAside(th.id)
}

// The learner's data as the screens see it, loaded through the content port and kept in
// step with the host after every change (docs/ui-data.md). Screens read these reactive
// fields; every write goes through `call`, which shows a refused call as a learner message.
import { connectPort } from '../bridge'
import { toPortError, type ContentPort } from '../bridge/port'
import type * as W from '../bridge/wire'
import { t } from '../i18n'
import { toast } from '../ui/toast.svelte'
import { errorLine, errorMessage, type ErrorMessage } from './errors'
import { asInitialPrompt, type InitialPrompt } from './initial-prompt'

import { BUILTIN_TOPICS, packIdOf, taskOfSession, threadIdOf, type BuiltinTopic } from './ids'

export { BUILTIN_TOPICS, packIdOf, sessionIdOf, taskOfSession, threadIdOf, type BuiltinTopic } from './ids'

export const DEFAULT_PREFS: W.Preferences = { theme: 'dark', grid: true, mode: 'guided', skills_off: [], plan_view: 'list', locale: 'auto' }

/** A receipt the store recorded in a thread, with when. */
export interface RecordedReceipt {
  receipt: W.Receipt
  at: number
}

/** A finished assessment run of a topic with its core result. */
export interface RunResult {
  run: W.RunStatus
  topic: string
  result: W.AssessmentResult
}

/** Thread state fields the UI keeps in `view` (JSON in the store). */
export interface ThreadView {
  /** Assessment runs the learner discarded (the store keeps them; they are no longer offered). */
  discarded?: string[]
  /** A lesson a model drafted for this own topic (docs/generation.md): its pack. */
  pack?: { id: string; rev: number }
  /** The question that started this own topic (initial-prompt.svelte.ts). */
  initial_prompt?: InitialPrompt
}

/** The part of a thread's working state one write changes. */
export type ThreadPatch = Partial<Pick<W.ThreadState, 'draft' | 'scene' | 'view' | 'note'>>

function receiptsOf(detail: W.ThreadDetail | undefined): RecordedReceipt[] {
  if (!detail) return []
  const out: RecordedReceipt[] = []
  for (const m of detail.messages) {
    const r = m.attachment as W.Receipt | null
    if (m.kind === 'system' && m.attempt_id && r && typeof r === 'object' && 'session_id' in r) out.push({ receipt: r, at: m.created_utc })
  }
  return out
}

/** Built-in topics, and the threads of mixed checks and the solids lab (stage 04). */
function opensAtStart(th: W.ThreadSummary): boolean {
  return th.kind === 'lesson' && !!th.topic && (BUILTIN_TOPICS.includes(th.topic as BuiltinTopic) || th.topic === 'mixed' || th.topic === 'solids')
}

class AppData {
  status: 'loading' | 'ready' = $state('loading')
  /** Why the learner's data is not available (the store could not open); null when it is. */
  failure: ErrorMessage | null = $state.raw(null)
  packs: W.PackSummary[] = $state.raw([])
  threads: W.ThreadSummary[] = $state.raw([])
  /** Opened threads by id (built-in topics are opened at start). */
  details: Record<string, W.ThreadDetail> = $state.raw({})
  notes: W.Note[] = $state.raw([])
  prefs: W.Preferences = $state.raw(DEFAULT_PREFS)
  plan: W.PlanBook = $state.raw({ revisions: [], active: null })
  openRuns: W.RunStatus[] = $state.raw([])
  results: RunResult[] = $state.raw([])
  /** Clock for relative times; ticks every minute. */
  now: number = $state(Date.now())
  /** Threads being deleted or already deleted in this window: a late reply is not stored there. */
  #gone = new Set<string>()
  /** Web demo only: changes last for this tab. */
  sessionOnly = $state(false)

  #port: ContentPort | null = null
  #starting: Promise<void> | null = null

  get port(): ContentPort | null {
    return this.#port
  }

  get host(): 'native' | 'web' | null {
    return this.#port?.host ?? null
  }

  /** Starts again on this port (unit tests on the real core). */
  restart(port: ContentPort): Promise<void> {
    this.#starting = this.#load(port)
    return this.#starting
  }

  /** Connects the port and loads everything the screens show. Safe to call again. */
  start(port?: ContentPort): Promise<void> {
    this.#starting ??= this.#load(port)
    return this.#starting
  }

  async #load(given?: ContentPort) {
    try {
      this.#port = given ?? (await connectPort())
    } catch (e) {
      // No port at all (a wrong build): the screens still render, every write is refused.
      this.failure = errorMessage(toPortError({ code: 'unavailable', message: String(e), retryable: false }))
      this.status = 'ready'
      return
    }
    const port = this.#port
    const web = port as ContentPort & { notices?: readonly string[]; sessionOnly?: boolean }
    if (web.sessionOnly) {
      this.sessionOnly = true
      toast.show(t('error.store.sessionOnly'), { tone: 'alert' })
    }
    if (web.notices?.includes('corrupt')) toast.show(t('error.store.damagedMovedAside'), { tone: 'alert' })
    try {
      this.packs = await port.packList()
    } catch (e) {
      this.failure = errorMessage(e)
    }
    try {
      await this.reload()
    } catch (e) {
      this.failure = errorMessage(e)
      // The desktop app shows a page about it instead of the screen (shell/StoreProblem.svelte).
      if (port.host === 'web') toast.show(errorLine(e), { tone: 'alert' })
    }
    if (typeof window !== 'undefined') setInterval(() => (this.now = Date.now()), 60_000)
    this.status = 'ready'
  }

  /** Reads all learner data again (after a restore, or at start). Throws the first refusal. */
  async reload() {
    const port = this.#need()
    const [threads, notes, prefs, plan, open] = await Promise.all([
      port.threadList({ include_archived: true }),
      port.noteList(),
      port.preferencesGet(),
      port.planGet(),
      port.runsOpen(),
    ])
    const details: Record<string, W.ThreadDetail> = {}
    await Promise.all(
      threads
        .filter(opensAtStart)
        .map(async (th) => {
          details[th.id] = await port.threadOpen({ thread_id: th.id })
        }),
    )
    const results: RunResult[] = []
    for (const d of Object.values(details)) {
      for (const run of d.runs.filter((r) => r.finished)) {
        results.push({ run, topic: d.thread.topic ?? '', result: await port.runFinish({ run_id: run.run_id }) })
      }
    }
    results.sort((a, b) => b.result.finished_utc - a.result.finished_utc)
    this.threads = threads
    this.details = details
    this.notes = notes
    this.prefs = prefs
    this.plan = plan
    this.openRuns = open
    this.results = results
    this.failure = null
  }

  /**
   * Reads again what a sync changed. Threads that are open keep their details; the ones that
   * are gone leave.
   */
  async pulled(changed: { threads: string[]; notes: string[]; settings: boolean; all: boolean }) {
    const port = this.#need()
    if (changed.all || changed.threads.length) {
      const listed = await port.threadList({ include_archived: true })
      const threads = listed.filter((th) => !this.isGone(th.id))
      const want = threads.filter((th) => (changed.all || changed.threads.includes(th.id)) && (this.details[th.id] || opensAtStart(th)))
      const read = await Promise.all(want.map((th) => port.threadOpen({ thread_id: th.id })))
      const here = new Set(threads.map((th) => th.id))
      const details = Object.fromEntries(Object.entries(this.details).filter(([id]) => here.has(id)))
      for (const d of read) {
        // A draft saved while this was read is newer than what was read.
        const mine = details[d.thread.id]?.state
        details[d.thread.id] = mine && mine.seq > (d.state?.seq ?? 0) ? { ...d, state: mine } : d
      }
      this.threads = threads
      this.details = details
    }
    if (changed.all || changed.notes.length || changed.threads.length) this.notes = await port.noteList()
    if (changed.all || changed.settings) this.prefs = await port.preferencesGet()
  }

  #need(): ContentPort {
    // A store that could not open refuses every call itself, with its own code.
    if (!this.#port) throw toPortError({ code: 'unavailable', message: 'no content port', retryable: false })
    return this.#port
  }

  /**
   * Runs one port call. A refusal is shown to the learner (unless `quiet`) and returned as
   * null, so callers keep what is on screen: nothing changed on the host either.
   */
  async call<T>(f: (port: ContentPort) => Promise<T>, opts: { quiet?: boolean } = {}): Promise<T | null> {
    try {
      return await f(this.#need())
    } catch (e) {
      if (!opts.quiet) toast.show(errorLine(e), { tone: 'alert' })
      return null
    }
  }

  /** Like `call`, but the refusal is thrown (as a PortError) for callers that show it in place. */
  async attempt<T>(f: (port: ContentPort) => Promise<T>): Promise<T> {
    try {
      return await f(this.#need())
    } catch (e) {
      throw toPortError(e)
    }
  }

  // ------------------------------------------------------------------ packs and evidence

  pack(topic: string | null | undefined): W.PackSummary | undefined {
    return topic ? this.packs.find((p) => p.id === packIdOf(topic)) : undefined
  }

  receipts(topic: string): RecordedReceipt[] {
    return receiptsOf(this.details[threadIdOf(topic)])
  }

  /** Tasks of a topic solved so far (by receipts the core issued). */
  solvedTasks(topic: string): Set<string> {
    return new Set(this.receipts(topic).filter((r) => r.receipt.solved).map((r) => taskOfSession(r.receipt.session_id)))
  }

  // ------------------------------------------------------------------ threads

  threadSummary(id: string): W.ThreadSummary | undefined {
    return this.threads.find((th) => th.id === id)
  }

  #putThread(th: W.ThreadSummary) {
    const rest = this.threads.filter((x) => x.id !== th.id)
    this.threads = [th, ...rest]
  }

  /** Opens (creating on first use) the thread of a built-in topic. */
  async topicThread(topic: string, title: string, subject: string): Promise<W.ThreadDetail> {
    const id = threadIdOf(topic)
    const port = this.#need()
    if (!this.threadSummary(id)) {
      const th = await port.threadCreate({ id, subject, title, kind: 'lesson', topic })
      this.#putThread(th)
    }
    return this.refresh(id)
  }

  /** Reads a thread again from the host. */
  async refresh(id: string): Promise<W.ThreadDetail> {
    const d = await this.#need().threadOpen({ thread_id: id })
    this.details = { ...this.details, [id]: d }
    this.#putThread(d.thread)
    return d
  }

  /** Creates one of the learner's own topics (D-68, "My topics"). */
  async createOwn(id: string, title: string): Promise<W.ThreadSummary> {
    const th = await this.#need().threadCreate({ id, subject: 'mine', title, kind: 'own', topic: null })
    this.#putThread(th)
    return th
  }

  async renameThread(id: string, title: string) {
    this.#putThread(await this.#need().threadRename({ thread_id: id, title }))
  }

  async pinThread(id: string, pinned: boolean) {
    this.#putThread(await this.#need().threadPin({ thread_id: id, pinned }))
  }

  /** How the tutor answers in this thread (kept on the thread). */
  async setThreadMode(id: string, mode: W.ChatMode) {
    this.#putThread(await this.#need().threadSetMode({ thread_id: id, mode }))
  }

  /** Deletes a thread with its conversation; its library notes stay, without the link. */
  async deleteThread(id: string) {
    this.#gone.add(id)
    try {
      await this.#need().threadDelete({ thread_id: id })
    } catch (e) {
      this.#gone.delete(id)
      throw e
    }
    this.threads = this.threads.filter((th) => th.id !== id)
    const { [id]: _gone, ...details } = this.details
    this.details = details
    this.openRuns = this.openRuns.filter((r) => r.thread_id !== id)
    this.notes = this.notes.map((n) => (n.thread_id === id ? { ...n, thread_id: null } : n))
  }

  isGone(id: string): boolean {
    return this.#gone.has(id)
  }

  /** The last state write of each thread: the next one starts after it. */
  #writes = new Map<string, Promise<unknown>>()

  /**
   * Saves part of a thread's working state. Writes of one thread run one after another, each on
   * the result of the one before, so two of them neither lose a field nor end as `stale`.
   */
  saveThreadState(id: string, patch: ThreadPatch | (() => ThreadPatch)): Promise<W.ThreadState> {
    const write = (this.#writes.get(id) ?? Promise.resolve()).catch(() => undefined).then(() => this.#writeState(id, typeof patch === 'function' ? patch() : patch))
    this.#writes.set(id, write)
    const done = () => {
      if (this.#writes.get(id) === write) this.#writes.delete(id)
    }
    write.then(done, done)
    return write
  }

  /** `seq` always grows (two windows: `stale`). */
  async #writeState(id: string, patch: ThreadPatch) {
    const port = this.#need()
    const prev = this.details[id]?.state
    const next = {
      thread_id: id,
      seq: Math.max((prev?.seq ?? 0) + 1, Date.now()),
      note: patch.note ?? prev?.note ?? '',
      draft: patch.draft ?? prev?.draft ?? '',
      scene: patch.scene !== undefined ? patch.scene : (prev?.scene ?? null),
      view: patch.view !== undefined ? patch.view : (prev?.view ?? null),
    }
    const st = await port.threadStateSave(next)
    const d = this.details[id]
    if (d) this.details = { ...this.details, [id]: { ...d, state: st } }
    return st
  }

  viewOf(id: string): ThreadView {
    const v = this.details[id]?.state?.view as ThreadView | null | undefined
    if (!v || typeof v !== 'object') return {}
    // Stored data is JSON from a file or another version: keep only what has the expected shape.
    const discarded = Array.isArray(v.discarded) ? v.discarded.filter((x): x is string => typeof x === 'string') : undefined
    const p = v.pack as { id?: unknown; rev?: unknown } | undefined
    const pack = p && typeof p === 'object' && typeof p.id === 'string' && typeof p.rev === 'number' ? { id: p.id, rev: p.rev } : undefined
    return { ...v, discarded, pack, initial_prompt: asInitialPrompt(v.initial_prompt) }
  }

  // ------------------------------------------------------------------ notes

  noteOf(threadId: string): W.Note | undefined {
    return this.notes.find((n) => n.thread_id === threadId)
  }

  /** Saves the note of a thread. `base` is the text the screen started from (docs/sync.md). */
  async saveNote(threadId: string, topic: string | null, body: string, base?: string): Promise<W.Note | null> {
    const port = this.#need()
    const id = `n-${threadId}`
    if (!body.trim()) {
      if (this.notes.some((n) => n.id === id)) {
        const left = (await port.noteDelete({ note_id: id, base })) ?? null
        this.notes = [...(left ? [left] : []), ...this.notes.filter((n) => n.id !== id)]
        return left
      }
      return null
    }
    const note = await port.noteSave({ id, topic, thread_id: threadId, body, base })
    this.notes = [note, ...this.notes.filter((n) => n.id !== id)]
    return note
  }

  // ------------------------------------------------------------------ preferences

  async setPrefs(patch: W.PreferencePatch): Promise<boolean> {
    const before = this.prefs
    this.prefs = { ...before, ...patch }
    const saved = await this.call((p) => p.preferencesUpdate(patch))
    if (!saved) {
      this.prefs = before
      return false
    }
    this.prefs = saved
    return true
  }

  // ------------------------------------------------------------------ runs

  async refreshRuns() {
    this.openRuns = await this.#need().runsOpen()
  }

  addResult(r: RunResult) {
    this.results = [r, ...this.results.filter((x) => x.run.run_id !== r.run.run_id)]
    this.openRuns = this.openRuns.filter((x) => x.run_id !== r.run.run_id)
  }

  // ------------------------------------------------------------------ plan

  setPlan(book: W.PlanBook) {
    this.plan = book
  }
}

export const data = new AppData()

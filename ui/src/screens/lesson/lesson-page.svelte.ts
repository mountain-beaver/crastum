// The lesson screen's page state: which thread and topic are open, what is loaded and saved,
// the scroll of the feed, the live model, notes and focus. The conversation itself (sending,
// Retry, the offline script, checks) is lesson-talk.svelte.ts.
import { tick, untrack } from 'svelte'
import { MediaQuery } from 'svelte/reactivity'
import type { ChatMode } from '../../lib/bridge/chat'
import { content } from '../../lib/bridge/content'
import { data } from '../../lib/data/app.svelte'
import { places } from '../../lib/data/places.svelte'
import { tutor } from '../../lib/data/tutor.svelte'
import { t } from '../../lib/i18n'
import { router } from '../../lib/router/router.svelte'
import { toast } from '../../lib/ui'
import { localizedTopic } from '../lab/topic-text'
import { evidenceOf, openLesson, planStore, topicDone } from '../plan/plan.svelte'
import { nextAfter, stepTitle, untried } from '../plan/step'
import { practice } from '../practice/practice.svelte'
import { restoreAnswerAside, restoreCheckAside, watchCheckAside } from './aside'
import { AutoScroll } from './autoscroll.svelte'
import { CoreSample } from './core-sample.svelte'
import { TopicFind } from './find.svelte'
import { LessonTalk } from './lesson-talk.svelte'
import { Portions } from './portions.svelte'
import { PracticeFlow } from './practice.svelte'
import { currentReadout } from './offline-chat'
import { clearNewAnswer } from './replies'
import { changeMode, dropNoteSave, flush, loadLesson, loadOwn, saveNote, saveWorkingState, storeNote } from './session'
import { lessonRequest, lessonThread, type Attachment, type LessonThread } from './state.svelte'
import { applyScene, type SceneBlock } from './visuals/scene'

/** After a jump the message stays in its place while drawings above it get their final size. */
const HOLD_MS = 3000

/** How long the sample rests before the window's title names it. */
const TITLE_REST_MS = 300

export class LessonPage {
  readonly sample = new CoreSample()
  readonly scroll = new AutoScroll()
  readonly portions = new Portions()

  // ---------------------------------------------------------------- thread and topic

  readonly current = $derived(content.thread(router.threadId))
  readonly topic = $derived.by(() => {
    const topic = content.topic(this.current?.topic ?? null)
    return topic ? localizedTopic(topic) : undefined
  })
  /** Scene answers in the attempts list are named as the explorer names them. */
  readonly sceneOf = $derived(this.topic ? { topic: this.topic.id, param: content.lesson(this.topic.id).scene.param } : {})
  /** The learner's own topic (D-61): the conversation only, unless a lesson was drafted on it. */
  readonly own = $derived(this.current && this.current.topic === null ? this.current : null)
  readonly title = $derived(this.current ? this.topic?.title ?? content.threadTitle(this.current) : t('shell.route.lesson'))
  readonly thread: LessonThread | undefined = $derived(this.current ? lessonThread(this.current.id, this.topic ?? null) : undefined)

  /** The lesson a model drafted for this own topic, once saved (docs/generation.md). */
  readonly generated = $derived.by(() => {
    if (!this.own) return undefined
    const link = data.viewOf(this.own.id).pack
    return link ? tutor.generatedPack(link.id) : undefined
  })

  /**
   * Progress of the learner’s plan, not of a fixed catalogue (D-68): plan topics done by evidence
   * or solved in this window. Hidden on the learner’s own topics and when the plan has no topics.
   */
  readonly planProgress = $derived.by(() => {
    const order = planStore.order
    if (!this.topic || !order.length) return null
    const n = order.filter((id) => topicDone(evidenceOf(id))).length
    return { n, total: order.length }
  })

  /** The next step of the goal; null hides the button. `allDone` says why in one line. */
  readonly #after = $derived(nextAfter(this.current?.topic ?? ''))
  readonly next = $derived.by(() => {
    const goal = this.#after
    if (goal.kind === 'step') {
      const { id } = goal
      return { title: stepTitle(id), open: () => openLesson(id) }
    }
    if (goal.kind !== 'none') return null
    const list = content.threads()
    const i = list.findIndex((th) => th.id === router.threadId)
    const th = [...list.slice(i + 1), ...list.slice(0, i)].find((x) => x.topic && untried(x.topic))
    const tp = th ? content.topic(th.topic) : undefined
    return th && tp ? { title: localizedTopic(tp).title, open: () => router.openThread(th.id) } : null
  })
  readonly allDone = $derived(this.#after.kind === 'done')

  readonly statusLine = $derived(
    tutor.active
      ? t('lesson.status.model', { provider: tutor.active.label })
      : this.topic
        ? t(data.host === 'web' ? 'lesson.status.web' : 'lesson.status.local')
        : t('lesson.status.none'),
  )

  /** An assessment run (exam or check) is currently open and forbids tutor help. */
  readonly examOpen = $derived(
    practice.attempt !== null ||
      data.openRuns.some((r) => !r.finished && !(r.thread_id && (data.viewOf(r.thread_id).discarded ?? []).includes(r.run_id))),
  )
  /** "Ask about selection" is available when Solo, an exam, and an open check do not forbid the tutor. */
  get canQuote(): boolean {
    return !!this.thread && !this.thread.solo && !this.talk.checking && !this.examOpen
  }
  /** "Ask about this" after a task verdict is hidden in Solo and while an exam is open. */
  readonly canAskTask = $derived(!!this.thread && !this.thread.solo && !this.examOpen)

  /** The notes panel covers the whole conversation: what is under it is out of reach (NotesPanel.svelte). */
  readonly narrow = new MediaQuery('(max-width: 649px)')
  readonly landscape = new MediaQuery('(max-height: 480px) and (min-width: 560px)')

  // ---------------------------------------------------------------- the elements of the screen

  feed: HTMLDivElement | undefined = $state()
  column: HTMLDivElement | undefined = $state()
  /** The composer component: the error card opens its model menu. */
  composer: { openModels: () => unknown } | undefined = $state()
  composerInput: HTMLTextAreaElement | undefined = $state()
  footerHeight = $state(0)

  notesOpen = $state(false)
  attemptsOpen = $state(false)
  /** The model card a reply of this visit brought: only that one plays its movement by itself. */
  arrived = $state('')

  readonly talk: LessonTalk
  readonly find: TopicFind

  /** Threads whose stored data is being read. */
  readonly #loading = new WeakSet<LessonThread>()
  #notesFromPlan = false
  /** The "added to notes" toast: its only job is to lead to the notes. */
  #notesToast = 0
  /** Thread currently executing a one-time jump to a message, so scroll restore yields to it. */
  #jumping: LessonThread | null = null

  /** Made while the screen's component starts: it registers the screen's effects. */
  constructor() {
    this.talk = new LessonTalk(this)
    this.find = new TopicFind(this)
    this.#persist()
    this.#follows()
    this.#notes()
  }

  /** The thread's data is read on the first visit and saved as it changes. */
  #persist() {
    // Explorer, draft, note and task come from the store.
    $effect(() => {
      const th = this.thread
      if (!th || th.loaded || this.#loading.has(th)) return
      this.#loading.add(th)
      void (this.topic ? loadLesson(th, this.topic) : loadOwn(th))
    })

    // The explorer and the composer draft are saved a moment after they change; leaving saves at once.
    $effect(() => {
      const th = this.thread
      if (!th) return
      void th.value
      void th.shift
      void th.draft
      void th.queued
      saveWorkingState(th)
    })
    $effect(() => {
      const th = this.thread
      return () => {
        if (th) flush(th)
      }
    })
    $effect(() => {
      const th = this.thread
      const port = places.port
      if (!th || !th.loaded || !port) return
      void restoreCheckAside(
        th,
        () => this.thread === th,
        (threadId) => new PracticeFlow({ port: () => tutor.port, threadId, places: () => places.port }),
        port,
      )
    })
    $effect(() => {
      const th = this.thread
      const s = th?.session
      const port = places.port
      if (!th || !s || !port) return
      void restoreAnswerAside(th, s, () => this.thread === th && th.session?.view.session_id === s.view.session_id, port)
    })
    $effect(() => {
      const th = this.thread
      const port = places.port
      if (!th || !port) return
      watchCheckAside(th, port)
    })
  }

  /** What follows the page: the window's title, the feed's scroll and the room for toasts. */
  #follows() {
    // A new title makes WebKit paint the whole window again: while the slider moves it waits.
    $effect(() => {
      const s = this.sample.state
      const sample = s.kind === 'ready' && this.topic?.id === 'sine'
      const title = sample
        ? t(s.source === 'native' ? 'app.documentTitleWithNativeSample' : 'app.documentTitleWithSample', { angle: s.angle, value: s.value })
        : t('app.pageTitle', { page: this.title })
      const wait = setTimeout(() => (document.title = title), sample ? TITLE_REST_MS : 0)
      return () => clearTimeout(wait)
    })

    $effect(() => (this.feed && this.column ? this.scroll.attach(this.feed, this.column) : undefined))

    // Back where the learner left the topic; a conversation opened for the first time starts at its end.
    $effect(() => {
      const th = this.thread
      const el = this.feed
      if (!th || !el || !th.loaded) return
      this.column?.style.removeProperty('min-height')
      if (this.#jumping === th || untrack(() => lessonRequest.message?.threadId === th.id)) return
      const top = th.scroll
      void tick().then(() => {
        if (this.thread !== th || this.#jumping === th) return
        this.#backTo(th, el, top)
        this.portions.fill(th, el, (by) => this.scroll.shifted(by))
      })
    })

    // A one-time jump to a specific message (e.g. from Ctrl+K) wins over the restored scroll position.
    $effect(() => {
      if (!lessonRequest.message || !this.thread || !this.feed) return
      const th = this.thread
      const messageId = consumeMessageRequest(th)
      if (!messageId) return
      const el = this.feed
      const top = untrack(() => th.scroll)
      this.column?.style.removeProperty('min-height')
      void untrack(() => this.goToMessage(messageId)).then((found) => {
        // The message is gone meanwhile: the topic opens as it always does.
        if (!found && this.thread === th) this.#backTo(th, el, top)
      })
    })
    // A jump that did not happen before the learner left the topic is forgotten.
    $effect(() => {
      const id = this.thread?.id
      return () => {
        this.#letGo()
        if (id && lessonRequest.message?.threadId === id) lessonRequest.message = null
      }
    })

    $effect(() => {
      const id = this.thread?.id
      if (id) clearNewAnswer(id)
    })

    // The toast region belongs to the shell; it reads --toast-offset to stay above this footer.
    $effect(() => {
      const root = document.documentElement
      root.style.setProperty('--toast-offset', `${Math.round(this.footerHeight) + 12}px`)
      return () => root.style.removeProperty('--toast-offset')
    })
  }

  #notes() {
    // Reflection on the plan opens the lesson with its notes. The row that asked is gone, so focus
    // goes to the page heading when they close (E8).
    $effect(() => {
      if (this.current && lessonRequest.notesFor === this.current.id) {
        lessonRequest.notesFor = null
        this.#notesFromPlan = true
        this.notesOpen = true
      }
    })
    // A shaky skill on a place page can open its topic with a one-time excerpt in the composer.
    $effect(() => {
      if (!lessonRequest.attach || !this.thread) return
      consumeAttachRequest(this.thread, this.canAskTask, (a) => untrack(() => this.attachExcerpt(a)))
    })
    // The toast leaves once the notes are open.
    $effect(() => {
      if (this.notesOpen) untrack(() => toast.dismiss(this.#notesToast))
    })
  }

  // ---------------------------------------------------------------- scroll and focus

  onscroll = () => {
    if (this.thread?.loaded && this.feed) this.thread.scroll = this.portions.place(this.thread, this.feed)
  }

  /** Where the learner left the topic, or the end of a conversation opened for the first time. */
  #backTo(th: LessonThread, feed: HTMLDivElement, top: number | null) {
    if (top === null && !th.topic) this.scroll.toEnd()
    else {
      this.scroll.release()
      this.portions.goTo(th, feed, top ?? 0)
    }
  }

  async readAnswer() {
    const thread = this.thread
    await tick()
    const { column, feed } = this
    if (!column || !feed || thread !== this.thread) return
    this.portions.finish()
    const questions = column.querySelectorAll<HTMLElement>('[data-testid="sent-message"]')
    const question = questions[questions.length - 1]?.parentElement
    if (!question) return
    const offset = Math.max(0, question.getBoundingClientRect().top - column.getBoundingClientRect().top - 16)
    // Keep room for the rest of this turn, even before its first word arrives.
    column.style.minHeight = `calc(100% + ${offset}px)`
    this.scroll.readFrom(offset)
  }

  async follow(smooth = true) {
    await tick()
    this.scroll.toEnd({ smooth })
  }

  /** Scrolls the feed so `messageId` stands near the top and, unless `focus` is off, gives it focus
   *  without a visible jump. Returns false when the message is not present in the current thread. */
  async goToMessage(messageId: string, { focus = true } = {}): Promise<boolean> {
    const thread = this.thread
    if (!thread) return false
    this.#jumping = thread
    try {
      return await this.#jump(thread, messageId, focus)
    } finally {
      if (this.#jumping === thread) this.#jumping = null
    }
  }

  async #jump(thread: LessonThread, messageId: string, focus: boolean): Promise<boolean> {
    // On a narrow window the notes cover the whole conversation.
    if (this.narrow.current) this.notesOpen = false
    // Wait a microtask before `flushSync()` inside `portions.finish`, so callers inside an `$effect` never flush synchronously during a Svelte flush.
    await tick()
    if (this.thread !== thread) return false
    this.portions.finish(thread)
    await tick()
    const { feed, column } = this
    if (!feed || !column || this.thread !== thread) return false
    const target = Array.from(column.querySelectorAll<HTMLElement>('[data-message-id]')).find(
      (el) => el.dataset.messageId === messageId,
    )
    if (!target) return false
    this.scroll.release()
    this.#hold(thread, feed, column, () => (target.isConnected ? target.getBoundingClientRect().top : null), () => 16)
    if (!focus) return true
    if (!target.hasAttribute('tabindex')) target.setAttribute('tabindex', '-1')
    target.focus({ preventScroll: true })
    return true
  }

  #letGo: () => void = () => {}

  /** Scrolls the feed so `measure()` lands `offset(feedHeight)` px below the top edge, and holds
   *  it there while drawings above get their final size, until the learner scrolls. `measure`
   *  gives null when the place is gone, undefined when it is not known for the moment. */
  holdPosition(measure: () => number | null | undefined, offset: (feedHeight: number) => number = () => 16) {
    const thread = this.thread
    const feed = this.feed
    const column = this.column
    if (!thread || !feed || !column) return
    this.scroll.release()
    this.#hold(thread, feed, column, measure, offset)
  }

  /** Stops holding the feed's position (for example before restoring scroll on Escape). */
  releaseHold() {
    this.#letGo()
  }

  /** Puts the measured position at `offset` below the feed's top and keeps it there while content grows. */
  #hold(
    thread: LessonThread,
    feed: HTMLElement,
    column: HTMLElement,
    measure: () => number | null | undefined,
    offset: (feedHeight: number) => number,
  ) {
    this.#letGo()
    let held = true
    let at = feed.scrollTop
    let retry: ReturnType<typeof setTimeout> | undefined
    const again = () => {
      if (Math.abs(feed.scrollTop - at) > 1) this.#letGo()
      else place()
    }
    const place = () => {
      const y = measure()
      if (y === null) {
        this.#letGo()
        return
      }
      if (y === undefined) {
        // The place is being read anew: look again soon.
        clearTimeout(retry)
        retry = setTimeout(again, 100)
        return
      }
      const rect = feed.getBoundingClientRect()
      const top = feed.scrollTop + y - rect.top - offset(rect.height)
      // Read from there: a place near the end must not start following a running reply.
      this.scroll.readFrom(top)
      at = feed.scrollTop
      thread.scroll = this.portions.place(thread, feed)
    }
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(again)
    const timer = setTimeout(() => this.#letGo(), HOLD_MS)
    this.#letGo = () => {
      held = false
      observer?.disconnect()
      clearTimeout(timer)
      clearTimeout(retry)
      this.#letGo = () => {}
    }
    place()
    if (held) observer?.observe(column)
  }

  focusDraft = () => {
    void tick().then(() => this.composerInput?.focus({ preventScroll: true }))
  }

  /** If the control in focus went away or was turned off (Stop, Retry, a quick question), focus goes to the draft. */
  keepFocus() {
    void tick().then(() => {
      const a = document.activeElement
      if (!a || a === document.body || !a.isConnected || a.matches(':disabled') || a.closest('dialog:not([open])')) this.composerInput?.focus({ preventScroll: true })
    })
  }

  toTask() {
    const el = document.querySelector<HTMLElement>('[data-testid="question"], [data-testid="generated-lesson"]')
    this.scroll.release()
    el?.scrollIntoView({ block: 'start' })
    el?.querySelector<HTMLElement>('input, button:not(:disabled), [tabindex="0"]')?.focus({ preventScroll: true })
  }

  finish(code: string) {
    if (code === 'blocked_assessment') router.go('practice', 'review')
    else this.toTask()
  }

  setMode = (next: ChatMode) => {
    if (this.thread) void changeMode(this.thread, this.topic, next)
  }

  // ---------------------------------------------------------------- one live model per topic

  /** The open task is answered with the model itself: Enter on its slider checks it. */
  sceneTask(th: LessonThread): boolean {
    return th.session?.view.input.kind === 'scene' && !th.solved && th.session.view.phase !== 'done'
  }

  reopen(th: LessonThread, block: SceneBlock, at: string) {
    if (applyScene(th, block)) th.sceneAt = at
  }

  // ---------------------------------------------------------------- attachments and notes

  attach = (kind: Attachment['kind']) => {
    const th = this.thread
    if (!th) return
    if (kind === 'notes') {
      if (!th.notes.trim()) {
        this.notesOpen = true
        return
      }
      th.attachment = { kind, text: th.notes.trim() }
      this.notesOpen = false
    } else if (this.topic) th.attachment = { kind: 'graph', text: currentReadout(th, this.topic) }
    this.focusDraft()
  }

  /** Attaches an excerpt from a tutor reply or finished task; offers Undo if replacing an existing attachment. */
  attachExcerpt = (attachment: Attachment) => {
    const th = this.thread
    if (!th) return
    const previous = th.attachment
    th.attachment = attachment
    if (previous) {
      toast.show(t('lesson.composer.attachmentReplaced'), {
        action: {
          label: t('action.undo'),
          run: () => {
            th.attachment = previous
            this.focusDraft()
          },
        },
      })
    }
    this.focusDraft()
  }

  onNotesClosed = () => {
    if (this.thread) flush(this.thread)
    if (this.#notesFromPlan) document.querySelector<HTMLElement>('#main h1[data-page-heading]')?.focus({ preventScroll: true })
    this.#notesFromPlan = false
  }

  /** One click under a reply: its text goes to the end of the topic's notes. */
  async saveToNotes(th: LessonThread, text: string): Promise<boolean> {
    const before = th.notes
    // Where a model or a plot stood in the reply, only its blank lines are left.
    const added = text.trim().replace(/\n{4,}/g, '\n\n')
    const body = before.trim() ? `${before.trimEnd()}\n\n${added}` : added
    th.notes = body
    // A save of the text typed just before would otherwise land after this one, without the reply.
    dropNoteSave(th)
    const saved = await data.call(() => storeNote(th))
    if (!saved) {
      // Typed meanwhile: that text stays, the failure was shown.
      if (th.notes === body) th.notes = before
      saveNote(th)
      return false
    }
    this.#notesToast = toast.show(t('lesson.notes.addedToast'), this.notesOpen ? {} : { action: { label: t('lesson.notes.view'), run: () => (this.notesOpen = true) } })
    return true
  }
}

/** Consumes a one-time attach request when its topic is open and loaded, attaching only if the tutor is allowed. */
export function consumeAttachRequest(th: LessonThread, canAsk: boolean, attach: (attachment: Attachment) => void): boolean {
  const req = lessonRequest.attach
  if (!req) return false
  if (req.threadId !== th.id) {
    lessonRequest.attach = null
    return false
  }
  if (!th.loaded) return false
  lessonRequest.attach = null
  if (!canAsk) return false
  if (th.session?.view.mode === 'solo' && th.session.view.phase !== 'done') return false
  attach(req.attachment)
  return true
}

/** Consumes a one-time message jump request once its thread is open and loaded. */
export function consumeMessageRequest(th: LessonThread): string | null {
  const req = lessonRequest.message
  if (!req) return null
  if (req.threadId !== th.id) {
    lessonRequest.message = null
    return null
  }
  if (!th.loaded) return null
  lessonRequest.message = null
  return req.messageId
}

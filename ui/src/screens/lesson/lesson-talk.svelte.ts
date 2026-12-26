// The conversation of the lesson screen: sending and Retry, the offline script without a model,
// the question kept until a model is connected, what an error card can do, and "Check
// understanding". The page around it is lesson-page.svelte.ts.
import { tick, untrack } from 'svelte'
import type { ChatMode, PlacedVisual } from '../../lib/bridge/chat'
import { content } from '../../lib/bridge/content'
import type { ProviderView } from '../../lib/bridge/tutor'
import type { Topic } from '../../lib/demo'
import { data } from '../../lib/data/app.svelte'
import { pendingInitialPrompt } from '../../lib/data/initial-prompt.svelte'
import { auto } from '../../lib/data/auto-connect.svelte'
import { subscriptions, type Subscriptions } from '../../lib/data/subscriptions.svelte'
import { tutor } from '../../lib/data/tutor.svelte'
import { locale, t } from '../../lib/i18n'
import { router } from '../../lib/router/router.svelte'
import { toast } from '../../lib/ui'
import { localizedTopic } from '../lab/topic-text'
import { closestTopics } from '../start/match'
import { ChatFlow, MAX_MESSAGE, clip, printable } from './chat.svelte'
import type { LessonPage } from './lesson-page.svelte'
import { offlineChips } from './offline'
import { answerOffline, askOffline, type OfflineResult } from './offline-chat'
import { PracticeFlow } from './practice.svelte'
import { enqueueDraft, joinQueued, restoreQueued, toastReplaced } from './queue'
import { flowFor, setReplyState } from './replies'
import { changeMode, flush, saveDraftNow, saveWorkingState } from './session'
import type { Attachment, ChatMessage, LessonThread } from './state.svelte'
import { applyScene, sceneSnapshot } from './visuals/scene'
import { tutorWaits } from './waits'

const waitingText = (id: string) => clip(pendingInitialPrompt.of(id)?.text.trim() ?? '', MAX_MESSAGE)

/** The lesson screen on show: a reply that went on without one speaks to it again. */
let shown: { talk: LessonTalk; page: LessonPage } | null = null
/** The screen, when it shows this topic. */
const screenOf = (th: LessonThread) => (shown && shown.page.thread === th ? shown : null)
/** Threads currently waiting for tutor settings or an opening task before sending. */
const preparing = new Set<string>()

/** Built-in topic of a thread, also when no screen currently shows it. */
function topicOf(th: LessonThread): Topic | undefined {
  const screen = screenOf(th)
  if (screen) return screen.page.topic
  const raw = content.topic(th.topic)
  return raw ? localizedTopic(raw) : undefined
}

/** True when the topic was deleted or archived for deletion: nothing more may be sent in it. */
function topicDeleted(th: LessonThread): boolean {
  if (data.isGone(th.id)) return true
  const row = data.threadSummary(th.id)
  if (row?.archived) return true
  return th.chatLoaded && data.status === 'ready' && !row
}

/** Applies the result of an offline reply, whether the topic is on show or not. */
function afterOffline(th: LessonThread, r: OfflineResult) {
  const screen = screenOf(th)
  const block = r.reply.offline?.visuals[0]?.block
  if (block?.kind === 'scene_update' && applyScene(th, block)) {
    th.sceneAt = `${r.reply.id}:0`
    if (screen) screen.page.arrived = th.sceneAt
    else saveWorkingState(th)
  }
  if (screen) {
    screen.talk.announced += 1
    void screen.page.readAnswer().then(() => {
      if (r.task) screen.page.toTask()
      else screen.page.keepFocus()
    })
  } else {
    setReplyState(th.id, 'new')
  }
}

/** An own topic without a model: the question is kept in the topic until one is connected. */
function keepForLater(th: LessonThread, text: string, attachment: Attachment | null, before?: () => void): boolean {
  const screen = screenOf(th)
  const waiting = screen ? screen.talk.waiting : waitingText(th.id) || null
  // One question waits, as plain text. Anything else stays in the composer, and the learner is told why.
  if (waiting || attachment || th.attachment || th.messages.some((m) => m.role === 'learner' && m.text === clip(text.trim(), MAX_MESSAGE))) {
    if (screen) {
      toast.show(t(data.host === 'web' ? 'lesson.connect.web' : 'lesson.connect.title'))
      void screen.page.follow()
    }
    return false
  }
  before?.()
  pendingInitialPrompt.put(th.id, { text: text.trim(), mode: th.mode === 'guided' ? 'guided' : 'explain' })
  void data.call(() => pendingInitialPrompt.save(th.id))
  void screen?.page.follow()
  return true
}

interface SendOpts {
  before?: () => void
  only?: ChatMode
  /** When set, leaving this topic or clearing `holding` cancels the wait before sending. */
  talk?: LessonTalk
}

/**
 * Normal send path for a topic, used both from the screen and when a queued message leaves
 * (including after the learner left the topic). False when the path refuses.
 */
async function sendToThread(th: LessonThread, text: string, attachment: Attachment | null, opts: SendOpts = {}): Promise<boolean> {
  // A send from the screen has its topic open; only a queued one can outlive it.
  const gone = () => !opts.talk && topicDeleted(th)
  if (gone() || !printable(text).trim()) return false
  const flow = flowFor(th, makeFlow)
  if (flow.phase !== 'idle' || preparing.has(th.id) || opts.talk?.holding) return false
  preparing.add(th.id)
  if (opts.talk) opts.talk.holding = true
  try {
    await tutor.start()
    while (th.opening) await th.opening.catch(() => undefined)
    if (gone() || flow.phase !== 'idle') return false
    if (opts.talk && (!opts.talk.holding || screenOf(th)?.talk !== opts.talk)) return false
    if (!opts.talk && !preparing.has(th.id)) return false
  } finally {
    preparing.delete(th.id)
    if (opts.talk) opts.talk.holding = false
  }
  const tp = topicOf(th)
  const screen = screenOf(th)
  if (!tutor.active) {
    if (!tp) return keepForLater(th, text, attachment, opts.before)
    opts.before?.()
    afterOffline(th, askOffline(th, tp, clip(text.trim(), MAX_MESSAGE), attachment))
    return true
  }
  opts.before?.()
  void flow.send(th, text, attachment, opts.only)
  if (screen) {
    void screen.page.readAnswer()
    // Never jump focus when a queued message leaves; only recover if the removed cross had focus.
    if (!opts.talk) screen.page.keepFocus()
  }
  return true
}

/** A message that was not sent goes back to the draft of its topic. */
function giveBack(th: LessonThread, gone: ChatMessage) {
  // The waiting question shows itself again; something typed meanwhile wins over the message.
  if (waitingText(th.id) === gone.text) return
  // A message waits behind it: both go back together, in the order they were written.
  if (th.queued) {
    if (gone.attachment && th.queued.attachment) toastReplaced(() => { th.attachment = gone.attachment ?? null })
    th.queued = { text: joinQueued(gone.text, th.queued.text), attachment: th.queued.attachment ?? gone.attachment ?? null }
    return
  }
  const restore = !th.draft.trim() && !th.attachment
  if (restore) {
    th.draft = gone.text
    th.attachment = gone.attachment ?? null
    saveWorkingState(th)
  }
  toast.show(t(restore ? 'lesson.request.cancelled' : 'lesson.request.cancelledKept'))
}

function startCheck(th: LessonThread, after: string | null, count?: number, ask?: string) {
  th.practice ??= new PracticeFlow({ port: () => tutor.port, threadId: th.id })
  void th.practice.start(after, count, ask)
}

/** Moves the model as replies ask, and puts it back when a reply starts over. */
function sceneMoves() {
  // State of the model before a reply moved it.
  const before = new Map<string, Pick<LessonThread, 'value' | 'shift' | 'picture' | 'sceneAt'>>()
  return {
    move(th: LessonThread, reply: ChatMessage, visual: PlacedVisual, index: number) {
      if (visual.block.kind !== 'scene_update') return
      const was = { value: th.value, shift: th.shift, picture: th.picture, sceneAt: th.sceneAt }
      if (!applyScene(th, visual.block)) return
      if (!before.has(reply.id)) before.set(reply.id, was)
      th.sceneAt = `${reply.id}:${index}`
      const screen = screenOf(th)
      if (screen) screen.page.arrived = th.sceneAt
      else saveWorkingState(th)
    },
    undo(th: LessonThread, reply: ChatMessage) {
      const was = before.get(reply.id)
      if (!was) return
      before.delete(reply.id)
      Object.assign(th, was)
      const screen = screenOf(th)
      if (!screen) saveWorkingState(th)
      else if (screen.page.arrived.startsWith(`${reply.id}:`)) screen.page.arrived = ''
    },
    forget: (reply: ChatMessage) => before.delete(reply.id),
    clear: () => before.clear(),
  }
}

/**
 * Reads subscriptions anew after a live `cli_rate_limited` failure on a subscription CLI
 * (no own API key), bypassing the 60 s freshness window.
 */
export function refreshRateLimit(
  code: string | null | undefined,
  provider: Pick<ProviderView, 'kind' | 'has_key'> | null | undefined,
  subs: Pick<Subscriptions, 'refresh'> = subscriptions,
): boolean {
  if (code !== 'cli_rate_limited' || !provider || !provider.kind.endsWith('_cli') || provider.has_key) return false
  void subs.refresh(true)
  return true
}

/** A reply ended: the topic list, the screen reader line and the provider's state follow. */
function replyEnded(th: LessonThread, reply: ChatMessage, asked?: ProviderView) {
  const screen = screenOf(th)
  const done = reply.chat?.state === 'done'
  setReplyState(th.id, done && !screen ? 'new' : null)
  // A failure announces itself (its card is an alert); a stopped reply is not an answer.
  if (done) {
    if (screen) screen.talk.announced += 1
    // The model answered, so an earlier failed test says nothing about it any more.
    const active = tutor.active
    if (active && reply.chat?.label?.startsWith(active.label)) tutor.noteTest(active.id, 'ok')
  } else if (reply.chat?.state === 'failed') {
    if (asked) {
      reply.chat.provider = asked.kind
      reply.chat.providerHasKey = asked.has_key
    }
    refreshRateLimit(reply.chat.code, asked)
  }
  screen?.page.keepFocus()
}

/** The flow of one topic. Its callbacks name no screen: the learner may be elsewhere. */
function makeFlow(): ChatFlow {
  const scene = sceneMoves()
  const asked = new Map<string, ProviderView | undefined>()
  return new ChatFlow({
    port: () => tutor.port,
    locale: () => locale.current,
    title: (th) => {
      const of = content.thread(th.id)
      return of ? content.threadTitle(of) : ''
    },
    scene: sceneSnapshot,
    onvisual: scene.move,
    onrestart: scene.undo,
    onstarted: (th) => {
      asked.set(th.id, tutor.active)
      setReplyState(th.id, 'answering')
    },
    onsent: (th, asked) => {
      // The question from Start is stored as a message now: it no longer waits.
      if (waitingText(th.id) === asked.text) void data.call(() => pendingInitialPrompt.take(th.id))
    },
    onwithdrawn: (th, gone) => {
      asked.delete(th.id)
      setReplyState(th.id, null)
      scene.clear()
      giveBack(th, gone)
    },
    tasks: (th) => data.host === 'native' && !th.solo,
    ontask: (th, reply, question) => {
      // In the topic that asked, on show or not. A check that is open ends for the new one.
      const open = !th.solo && !!th.practice && ['preparing', 'open'].includes(th.practice.phase)
      if (open) th.practice?.replace(reply.id, 1, question.text)
      else startCheck(th, reply.id, 1, question.text)
      void screenOf(th)?.page.follow()
    },
    onended: (th, reply) => {
      const provider = asked.get(th.id)
      asked.delete(th.id)
      scene.forget(reply)
      replyEnded(th, reply, provider)
    },
    gone: topicDeleted,
    onqueued: (th) => {
      saveWorkingState(th)
      if (!screenOf(th)) flush(th)
    },
    sendQueued: (th, item) =>
      sendToThread(th, item.text, item.attachment, {
        before: () => saveDraftNow(th),
      }),
  })
}

/** What a screen without a topic reads. */
let none: ChatFlow | undefined

export class LessonTalk {
  readonly #page: LessonPage
  /** The exchange of the topic on show. */
  readonly flow: ChatFlow = $derived.by(() => {
    const th = this.#page.thread
    return th ? flowFor(th, makeFlow) : (none ??= makeFlow())
  })
  /** Counts finished replies for the screen reader line. */
  announced = $state(0)
  /** Sending waits here for the settings, or for the generated lesson's task to open. */
  holding = $state(false)

  /** No model is connected: built-in topics answer with the script, own topics ask to connect one. */
  readonly noModel = $derived(tutor.ready && !tutor.active)
  readonly offline = $derived.by(() => !!this.#page.topic && this.noModel)

  /** A question that was not sent yet: typed on Start, or before any model was connected. */
  readonly waiting = $derived.by(() => {
    const own = this.#page.own
    const thread = this.#page.thread
    if (!own || !thread?.loaded) return null
    const pending = waitingText(own.id)
    const text = pending || (thread.messages.length ? '' : own.title)
    return text && !thread.messages.some((m) => m.role === 'learner' && m.text === text) ? text : null
  })

  readonly lastMessage = $derived.by(() => this.#page.thread?.messages.at(-1))
  /** Built-in lessons close to the learner's topic, offered as links while the topic has no answer. */
  readonly closest = $derived.by(() => (this.#page.own && this.waiting ? closestTopics(content.topics(), this.waiting, 3) : []))
  readonly chips = $derived.by(() => {
    const thread = this.#page.thread
    const topic = this.#page.topic
    if (!this.offline || !thread || !topic || thread.solo) return []
    return offlineChips(topic, thread.messages.findLast((m) => m.offline)?.offline?.intent ?? null)
  })

  readonly phase = $derived.by(() => {
    const thread = this.#page.thread
    if (this.holding) return 'sending' as const
    return thread && this.flow.busyIn(thread) ? this.flow.phase : ('idle' as const)
  })

  /** A Guided reply asked a question and the learner has not written yet (D-116). */
  readonly waits = $derived.by(() => {
    const thread = this.#page.thread
    return !!thread && this.phase === 'idle' && !!tutor.active && tutorWaits(thread.mode, this.lastMessage)
  })

  // ---- check understanding (D-103) and what an error card can do

  readonly practice = $derived.by(() => this.#page.thread?.practice ?? null)
  /** There is something to ask about, and no other request of the topic is on its way. */
  readonly canCheck = $derived.by(() => {
    const thread = this.#page.thread
    if (this.waits || data.host !== 'native' || this.phase !== 'idle' || thread?.solo) return false
    return !!thread?.messages.some((m) => m.role === 'tutor' && !m.reply && m.text.trim() && m.chat?.state !== 'failed')
  })
  readonly checking = $derived.by(() => !!this.practice && !this.#page.thread?.solo && ['preparing', 'open'].includes(this.practice.phase))
  readonly signIn = $derived(tutor.config?.kinds.find((k) => k.kind === tutor.active?.kind)?.sign_in ?? null)
  readonly canSwitch = $derived((tutor.config?.providers.length ?? 0) > 1)

  constructor(page: LessonPage) {
    this.#page = page
    shown = { talk: this, page }
    this.#effects()
  }

  #effects() {
    const page = this.#page
    // A question just typed on Start goes out at once; one kept from before waits for its button.
    $effect(() => {
      const id = page.own?.id
      if (!id || !this.waiting || !tutor.ready) return
      // At the start of the app a program may be connecting itself this moment (D-130).
      if (!tutor.active && data.host === 'native' && !auto.looked) return
      // Decided once: a model connected later sends it from the connect card, after its sign-in.
      if (pendingInitialPrompt.claim(id) && tutor.active) untrack(() => void this.askWaiting())
    })

    // Leaving gives up a message that is not on its way yet. A reply goes on (replies.ts).
    $effect(() => {
      void router.threadId
      return () => {
        this.holding = false
      }
    })
    $effect(() => () => {
      if (shown?.talk === this) shown = null
    })
  }

  // ---------------------------------------------------------------- sending

  /**
   * Runs `go` once the tutor's settings are read and no generated task is opening, so the request
   * carries the task's mode. False when another message is on its way or the learner left.
   */
  async #ready(th: LessonThread): Promise<boolean> {
    if (this.flow.phase !== 'idle' || this.holding || preparing.has(th.id)) return false
    preparing.add(th.id)
    this.holding = true
    try {
      await tutor.start()
      while (th.opening) await th.opening.catch(() => undefined)
      return this.holding && this.#page.thread === th && this.flow.phase === 'idle'
    } finally {
      preparing.delete(th.id)
      this.holding = false
    }
  }

  /**
   * Sends `text` as the learner's next message. False when it could not go anywhere. `only`
   * is the mode of this one reply, when it is not the thread's.
   */
  ask(text: string, attachment: Attachment | null, before?: () => void, only?: ChatMode): Promise<boolean> {
    const th = this.#page.thread
    if (!th) return Promise.resolve(false)
    return sendToThread(th, text, attachment, { before, only, talk: this })
  }

  send = () => {
    const th = this.#page.thread
    if (!th || this.holding) return
    if (this.flow.busyIn(th)) {
      if (this.flow.stopping) return
      if (enqueueDraft(th)) {
        saveWorkingState(th)
        void this.#page.follow()
      }
      return
    }
    const { draft, attachment } = th
    void this.ask(draft, attachment, () => {
      th.draft = ''
      th.attachment = null
    })
  }

  /** Moves the queued message back to the composer (before what is typed) and focuses it. */
  takeBack = () => {
    const th = this.#page.thread
    if (!th?.queued) return
    const item = th.queued
    th.queued = null
    restoreQueued(th, item)
    saveWorkingState(th)
    this.#page.focusDraft()
  }

  /** The learner types: Claude Code may start now, if they turned that on (Settings). */
  typing = () => {
    const th = this.#page.thread
    if (!th || !tutor.config?.claude_ready || tutor.active?.kind !== 'claude_cli') return
    this.flow.typing(th, th.draft, th.attachment)
  }

  /** Sends the question that waits in this topic, in the mode chosen with it. */
  async askWaiting() {
    const th = this.#page.thread
    const text = this.waiting
    if (!th || !text) return
    const mode = pendingInitialPrompt.of(th.id)?.mode
    if (mode && mode !== th.mode && !th.messages.length) await changeMode(th, undefined, mode)
    if (this.#page.thread === th) await this.ask(text, null)
  }

  async retry(question: ChatMessage) {
    const th = this.#page.thread
    const tp = this.#page.topic
    if (!th || !(await this.#ready(th))) return
    if (!tutor.active && tp) return this.offlineInstead(question)
    void this.flow.retry(th, question)
    void this.#page.readAnswer()
    this.#page.keepFocus()
  }

  /** The script answers a question the model did not. */
  offlineInstead(question: ChatMessage) {
    const th = this.#page.thread
    const topic = this.#page.topic
    if (!th || !topic || this.flow.phase !== 'idle') return
    const last = th.messages.at(-1)
    if (last?.chat && last.chat.state !== 'done' && !last.text.trim()) th.messages.pop()
    afterOffline(th, answerOffline(th, topic, question, false))
  }

  /** Asks for the explanation instead of an attempt. The draft and the chosen mode stay. */
  justExplain = () => {
    if (!tutor.active || this.phase !== 'idle') return
    // The button goes with the question: the focus moves on to the draft.
    this.#page.focusDraft()
    void this.ask(t('lesson.chat.justExplain'), null, undefined, 'explain')
  }

  stop = () => {
    const th = this.#page.thread
    if (th) preparing.delete(th.id)
    if (this.holding) {
      this.holding = false
      if (th?.queued) {
        const item = th.queued
        th.queued = null
        restoreQueued(th, item)
        saveWorkingState(th)
      }
    } else this.flow.stop()
  }

  // ---------------------------------------------------------------- check understanding

  /** Starts a check under the last message; one that is still open is shown instead. */
  checkUnderstanding = () => {
    const th = this.#page.thread
    if (!th || !this.canCheck) return
    if (!this.checking) startCheck(th, th.messages.at(-1)?.id ?? null)
    void tick().then(() => {
      const card = document.querySelector<HTMLElement>('[data-testid="micro-check"]')
      this.#page.scroll.release()
      card?.scrollIntoView({ block: 'nearest' })
      if (this.checking) card?.querySelector<HTMLElement>('input, textarea, button:not(:disabled)')?.focus({ preventScroll: true })
    })
  }
}

<script lang="ts">
  // One screen for every topic (docs/mvp-v2/DESIGN_SYSTEM.md 4.2): the learner's own and the
  // built-in ones are the same conversation up to 820 px wide. A built-in topic opens with its
  // question, a short explanation, its interactive model and the core's tasks; then the chat goes
  // on, with the connected model or, without one, with the offline script. The composer is a
  // footer outside the scrolling feed, so it never covers the text (C5). On landscape phones the
  // model stands beside the conversation (E4).
  import { onMount, tick, untrack } from 'svelte'
  import { MediaQuery } from 'svelte/reactivity'
  import type { ChatMode } from '../../lib/bridge/chat'
  import { content } from '../../lib/bridge/content'
  import { describeAnswer } from '../../lib/data/answer'
  import { data } from '../../lib/data/app.svelte'
  import { packIdOf } from '../../lib/data/ids'
  import { pendingInitialPrompt } from '../../lib/data/initial-prompt.svelte'
  import { tutor } from '../../lib/data/tutor.svelte'
  import { locale, t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Button, Empty, Icon, IconButton, PageHeading, Sheet, toast } from '../../lib/ui'
  import { useHeaderActions } from '../../shell/header-actions.svelte'
  import { mapStore } from '../plan/map.svelte'
  import { evidenceOf, planStore, topicDone } from '../plan/plan.svelte'
  import ConnectModel from '../start/ConnectModel.svelte'
  import { closestTopics } from '../start/match'
  import { AutoScroll } from './autoscroll.svelte'
  import { ChatFlow, MAX_MESSAGE, clip } from './chat.svelte'
  import ChatError from './ChatError.svelte'
  import ChatReply from './ChatReply.svelte'
  import Composer from './Composer.svelte'
  import ConsentSheet from './ConsentSheet.svelte'
  import { CoreSample, SAMPLE_ANGLE } from './core-sample.svelte'
  import CoreSampleLine from './CoreSampleLine.svelte'
  import GeneratedLesson from './GeneratedLesson.svelte'
  import JumpToLatest from './JumpToLatest.svelte'
  import MicroCheckCard from './MicroCheckCard.svelte'
  import NotesPanel from './NotesPanel.svelte'
  import { offlineChips } from './offline'
  import { answerOffline, askOffline, currentReadout, type OfflineResult } from './offline-chat'
  import { PracticeFlow } from './practice.svelte'
  import Question from './Question.svelte'
  import { changeMode, dropNoteSave, flush, loadLesson, loadOwn, saveNote, saveWorkingState, storeNote, submit } from './session'
  import { lessonRequest, lessonThread, type Attachment, type ChatMessage, type LessonThread } from './state.svelte'
  import TutorMessage from './TutorMessage.svelte'
  import TutorName from './TutorName.svelte'
  import { OPENING, applyScene, sceneSnapshot, sceneTarget, type SceneBlock } from './visuals/scene'
  import SceneCard from './visuals/SceneCard.svelte'

  const sample = new CoreSample()
  onMount(() => void sample.compute())

  // ---------------------------------------------------------------- thread and topic

  const current = $derived(content.thread(router.threadId))
  const topic = $derived(content.topic(current?.topic ?? null))
  /** Scene answers in the attempts list are named as the explorer names them. */
  const sceneOf = $derived(topic ? { topic: topic.id, param: content.lesson(topic.id).scene.param } : {})
  /** The learner's own topic (D-61): the conversation only, unless a lesson was drafted on it. */
  const own = $derived(current && current.topic === null ? current : null)
  const title = $derived(current ? content.threadTitle(current) : t('shell.route.lesson'))
  const thread: LessonThread | undefined = $derived(current ? lessonThread(current.id, topic ?? null) : undefined)

  // The thread's data (explorer, draft, note, task) is read from the store on the first visit.
  const loading = new WeakSet<LessonThread>()
  $effect(() => {
    const th = thread
    if (!th || th.loaded || loading.has(th)) return
    loading.add(th)
    void (topic ? loadLesson(th, topic) : loadOwn(th))
  })

  // The explorer and the composer draft are saved a moment after they change; leaving saves at once.
  $effect(() => {
    const th = thread
    if (!th) return
    void th.value
    void th.shift
    void th.draft
    saveWorkingState(th)
  })
  $effect(() => {
    const th = thread
    return () => {
      if (th) flush(th)
    }
  })

  /** The lesson a model drafted for this own topic, once saved (docs/generation.md). */
  const generated = $derived.by(() => {
    if (!own) return undefined
    const link = data.viewOf(own.id).pack
    return link ? tutor.generatedPack(link.id) : undefined
  })
  /**
   * Progress of the learner’s plan, not of a fixed catalogue (D-68): plan topics done by evidence
   * or solved in this window. Hidden on the learner’s own topics and when the plan has no topics.
   */
  const planProgress = $derived.by(() => {
    const order = planStore.order
    if (!topic || !order.length) return null
    const n = order.filter((id) => topicDone(evidenceOf(id))).length
    return { n, total: order.length }
  })
  /** The notes panel covers the whole conversation: what is under it is out of reach (NotesPanel.svelte). */
  const narrow = new MediaQuery('(max-width: 649px)')
  const landscape = new MediaQuery('(max-height: 480px) and (min-width: 560px)')

  const next = $derived.by(() => {
    const list = content.threads()
    const i = list.findIndex((th) => th.id === router.threadId)
    const th = list[(i + 1) % list.length]
    const tp = th ? content.topic(th.topic) : undefined
    return th && tp && th.id !== router.threadId ? { title: tp.title, open: () => router.openThread(th.id) } : null
  })

  $effect(() => {
    const s = sample.state
    document.title =
      s.kind === 'ready' && topic?.id === 'sine'
        ? t(s.source === 'native' ? 'app.documentTitleWithNativeSample' : 'app.documentTitleWithSample', { angle: SAMPLE_ANGLE, value: s.value })
        : t('app.pageTitle', { page: title })
  })

  // ---------------------------------------------------------------- feed scroll (restored per thread)

  let feed: HTMLDivElement | undefined = $state()
  let column: HTMLDivElement | undefined = $state()
  let composer: Composer | undefined = $state()
  let composerInput: HTMLTextAreaElement | undefined = $state()
  const scroll = new AutoScroll()

  $effect(() => (feed && column ? scroll.attach(feed, column) : undefined))

  // Back where the learner left the topic; a conversation opened for the first time starts at its end.
  $effect(() => {
    const th = thread
    const el = feed
    if (!th || !el || !th.loaded) return
    const top = th.scroll
    const end = top === null && !th.topic
    void tick().then(() => {
      if (thread !== th) return
      if (end) scroll.toEnd()
      else {
        scroll.release()
        el.scrollTop = top ?? 0
      }
    })
  })

  function onscroll() {
    if (thread?.loaded && feed) thread.scroll = feed.scrollTop
  }

  async function follow(smooth = true) {
    await tick()
    scroll.toEnd({ smooth })
  }

  // ---------------------------------------------------------------- footer height → toast offset

  let footerH = $state(0)

  // The toast region belongs to the shell; it reads --toast-offset to stay above this footer.
  $effect(() => {
    const root = document.documentElement
    root.style.setProperty('--toast-offset', `${Math.round(footerH) + 12}px`)
    return () => root.style.removeProperty('--toast-offset')
  })

  // ---------------------------------------------------------------- attachments and notes

  let notesOpen = $state(false)
  let attemptsOpen = $state(false)

  function focusDraft() {
    void tick().then(() => composerInput?.focus({ preventScroll: true }))
  }

  function attach(kind: Attachment['kind']) {
    if (!thread) return
    if (kind === 'notes') {
      if (!thread.notes.trim()) {
        notesOpen = true
        return
      }
      thread.attachment = { kind, text: thread.notes.trim() }
      notesOpen = false
    } else if (topic) thread.attachment = { kind: 'graph', text: currentReadout(thread, topic) }
    focusDraft()
  }

  // Reflection on the plan opens the lesson with its notes. The row that asked is gone, so focus
  // goes to the page heading when they close (E8).
  let notesFromPlan = false
  $effect(() => {
    if (current && lessonRequest.notesFor === current.id) {
      lessonRequest.notesFor = null
      notesFromPlan = true
      notesOpen = true
    }
  })

  function onNotesClosed() {
    if (thread) flush(thread)
    if (notesFromPlan) document.querySelector<HTMLElement>('#main h1[data-page-heading]')?.focus({ preventScroll: true })
    notesFromPlan = false
  }

  /** One click under a reply: its text goes to the end of the topic's notes. */
  async function saveToNotes(th: LessonThread, text: string): Promise<boolean> {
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
    const shown = toast.show(t('lesson.notes.addedToast'), notesOpen ? {} : { action: { label: t('lesson.notes.view'), run: () => (notesOpen = true) } })
    notesToast = shown
    return true
  }

  /** Its only job is to lead to the notes: it leaves once they are open. */
  let notesToast = 0
  $effect(() => {
    if (notesOpen) untrack(() => toast.dismiss(notesToast))
  })

  // ---------------------------------------------------------------- the conversation

  let consentOpen = $state(false)
  /** The model card a reply of this visit brought: only that one plays its movement by itself. */
  let arrived = $state('')

  /** The open task is answered with the model itself: Enter on its slider checks it. */
  const sceneTask = (th: LessonThread) => th.session?.view.input.kind === 'scene' && !th.solved && th.session.view.phase !== 'done'

  const flow = new ChatFlow({
    port: () => tutor.port,
    locale: () => locale.current,
    title: (th) => {
      const of = content.thread(th.id)
      return of ? content.threadTitle(of) : ''
    },
    scene: sceneSnapshot,
    onvisual(th, reply, visual, index) {
      if (visual.block.kind === 'scene_update' && applyScene(th, visual.block)) arrived = th.sceneAt = `${reply.id}:${index}`
    },
    onsent(th, asked) {
      // The question from Start is stored as a message now: it no longer waits.
      if (waitingText(th.id) === asked.text) void data.call(() => pendingInitialPrompt.take(th.id))
    },
    onwithdrawn: giveBack,
    onended(_th, reply) {
      // A failure announces itself (its card is an alert); a stopped reply is not an answer.
      if (reply.chat?.state === 'done') {
        announced += 1
        // The model answered, so an earlier failed test says nothing about it any more.
        const active = tutor.active
        if (active && reply.chat.label?.startsWith(active.label)) tutor.noteTest(active.id, 'ok')
      }
      keepFocus()
    },
  })
  let announced = $state(0)

  const waitingText = (id: string) => clip(pendingInitialPrompt.of(id)?.text.trim() ?? '', MAX_MESSAGE)

  /** No model is connected: built-in topics answer with the script, own topics ask to connect one. */
  const noModel = $derived(tutor.ready && !tutor.active)
  const offline = $derived(!!topic && noModel)
  /** A question that was not sent yet: typed on Start, or before any model was connected. */
  const waiting = $derived.by(() => {
    if (!own || !thread?.loaded) return null
    const pending = waitingText(own.id)
    const text = pending || (thread.messages.length ? '' : own.title)
    return text && !thread.messages.some((m) => m.role === 'learner' && m.text === text) ? text : null
  })
  const lastMessage = $derived(thread?.messages.at(-1))
  /** Built-in lessons close to the learner's topic, offered as links while the topic has no answer. */
  const closest = $derived(own && waiting ? closestTopics(content.topics(), waiting, 3) : [])
  const chips = $derived(offline && thread && topic && !thread.solo ? offlineChips(topic, thread.messages.findLast((m) => m.offline)?.offline?.intent ?? null) : [])

  /** Sending waits here for the settings, or for the generated lesson's task to open. */
  let holding = $state(false)
  const phase = $derived(holding ? 'sending' : thread && flow.busyIn(thread) ? flow.phase : 'idle')

  /**
   * Runs `go` once the tutor's settings are read and no generated task is opening, so the request
   * carries the task's mode. False when another message is on its way or the learner left.
   */
  async function ready(th: LessonThread): Promise<boolean> {
    if (flow.phase !== 'idle' || holding) return false
    holding = true
    try {
      await tutor.start()
      while (th.opening) await th.opening.catch(() => undefined)
      return holding && thread === th && flow.phase === 'idle'
    } finally {
      holding = false
    }
  }

  function afterOffline(r: OfflineResult) {
    const block = r.reply.offline?.visuals[0]?.block
    if (thread && block?.kind === 'scene_update' && applyScene(thread, block)) arrived = thread.sceneAt = `${r.reply.id}:0`
    announced += 1
    void follow().then(() => {
      if (r.task) toTask()
      else keepFocus()
    })
  }

  /** Sends `text` as the learner's next message. False when it could not go anywhere. */
  async function ask(text: string, attachment: Attachment | null, before?: () => void): Promise<boolean> {
    const th = thread
    const tp = topic
    if (!th || !text.trim() || !(await ready(th))) return false
    if (!tutor.active) {
      if (!tp) return keepForLater(th, text, before)
      before?.()
      afterOffline(askOffline(th, tp, clip(text.trim(), MAX_MESSAGE), attachment))
      return true
    }
    before?.()
    void flow.send(th, text, attachment).then(consent)
    void follow()
    return true
  }

  /** An own topic without a model: the question is kept in the topic until one is connected. */
  function keepForLater(th: LessonThread, text: string, before?: () => void): boolean {
    // One question waits, as plain text. Anything else stays in the composer, and the learner is told why.
    if (waiting || th.attachment || th.messages.some((m) => m.role === 'learner' && m.text === clip(text.trim(), MAX_MESSAGE))) {
      toast.show(t(data.host === 'web' ? 'lesson.connect.web' : 'lesson.connect.title'))
      void follow()
      return false
    }
    before?.()
    pendingInitialPrompt.put(th.id, { text: text.trim(), mode: th.mode === 'guided' ? 'guided' : 'explain' })
    void data.call(() => pendingInitialPrompt.save(th.id))
    void follow()
    return true
  }

  function consent() {
    if (flow.phase === 'consent') consentOpen = true
  }

  function send() {
    const th = thread
    if (!th) return
    const { draft, attachment } = th
    void ask(draft, attachment, () => {
      th.draft = ''
      th.attachment = null
    })
  }

  /** Sends the question that waits in this topic, in the mode chosen with it. */
  async function askWaiting() {
    const th = thread
    const text = waiting
    if (!th || !text) return
    const mode = pendingInitialPrompt.of(th.id)?.mode
    if (mode && mode !== th.mode && !th.messages.length) await changeMode(th, undefined, mode)
    if (thread === th) await ask(text, null)
  }

  async function retry(question: ChatMessage) {
    const th = thread
    const tp = topic
    if (!th || !(await ready(th))) return
    if (!tutor.active && tp) return offlineInstead(question)
    void flow.retry(th, question).then(consent)
    void follow()
    keepFocus()
  }

  /** The script answers a question the model did not. */
  function offlineInstead(question: ChatMessage) {
    const th = thread
    if (!th || !topic || flow.phase !== 'idle') return
    const last = th.messages.at(-1)
    if (last?.chat && last.chat.state !== 'done' && !last.text.trim()) th.messages.pop()
    afterOffline(answerOffline(th, topic, question, false))
  }

  // A question just typed on Start goes out at once; one kept from before waits for its button.
  $effect(() => {
    const id = own?.id
    if (!id || !waiting || !tutor.ready) return
    // Decided once: a model connected later sends it from the connect card, after its sign-in.
    if (pendingInitialPrompt.claim(id) && tutor.active) untrack(() => void askWaiting())
  })

  function stop() {
    if (holding) holding = false
    else flow.stop()
  }

  /** Allow: runs the digest the sheet showed; the draft is where the learner continues (E8). */
  function onAllow() {
    void flow.approve()
    void follow()
    focusDraft()
  }

  /** Declined (Cancel, Escape, close, scrim): nothing was sent, a new message goes back to the draft. */
  function onDecline() {
    const th = thread
    const gone = flow.decline()
    if (!gone || !th) return
    giveBack(th, gone)
    focusDraft()
  }

  /** A message that was not sent goes back to the draft of its topic. */
  function giveBack(th: LessonThread, gone: ChatMessage) {
    // The waiting question shows itself again; something typed meanwhile wins over the message.
    if (waitingText(th.id) === gone.text) return
    const restore = !th.draft.trim() && !th.attachment
    if (restore) {
      th.draft = gone.text
      th.attachment = gone.attachment ?? null
      saveWorkingState(th)
    }
    toast.show(t(restore ? 'lesson.request.cancelled' : 'lesson.request.cancelledKept'))
  }

  /** If the control in focus went away or was turned off (Stop, Retry, a quick question), focus goes to the draft. */
  function keepFocus() {
    void tick().then(() => {
      const a = document.activeElement
      if (!a || a === document.body || !a.isConnected || a.matches(':disabled') || a.closest('dialog:not([open])')) composerInput?.focus({ preventScroll: true })
    })
  }

  // Leaving the thread or the lesson while a model replies stops it (the reply is kept as interrupted).
  $effect(() => {
    void router.threadId
    return () => {
      holding = false
      consentOpen = false
      flow.stop()
    }
  })

  // ---------------------------------------------------------------- check understanding (D-103)

  const practice = $derived(thread?.practice ?? null)
  let practiceConsent = $state(false)
  /** There is something to ask about, and no other request of the topic is on its way. */
  const canCheck = $derived(
    data.host === 'native' && phase === 'idle' && !thread?.solo && !!thread?.messages.some((m) => m.role === 'tutor' && !m.reply && m.text.trim() && m.chat?.state !== 'failed'),
  )
  const checking = $derived(!!practice && !thread?.solo && ['preparing', 'consent', 'open'].includes(practice.phase))

  /** Starts a check under the last message; one that is still open is shown instead. */
  function checkUnderstanding() {
    const th = thread
    if (!th || !canCheck) return
    if (!checking) {
      th.practice ??= new PracticeFlow({ port: () => tutor.port, threadId: th.id })
      void th.practice.start(th.messages.at(-1)?.id ?? null)
    }
    void tick().then(() => {
      const card = document.querySelector<HTMLElement>('[data-testid="micro-check"]')
      scroll.release()
      card?.scrollIntoView({ block: 'nearest' })
      if (checking) card?.querySelector<HTMLElement>('input, textarea, button:not(:disabled)')?.focus({ preventScroll: true })
    })
  }

  // The sheet follows the card: the tasks and an answer in the learner's own words both ask.
  $effect(() => {
    practiceConsent = !!practice?.preview
  })

  // ---------------------------------------------------------------- what an error card can do

  const signIn = $derived(tutor.config?.kinds.find((k) => k.kind === tutor.active?.kind)?.sign_in ?? null)
  const canSwitch = $derived((tutor.config?.providers.length ?? 0) > 1)

  function setMode(next: ChatMode) {
    if (thread) void changeMode(thread, topic, next)
  }

  function toTask() {
    const el = document.querySelector<HTMLElement>('[data-testid="question"], [data-testid="generated-lesson"]')
    scroll.release()
    el?.scrollIntoView({ block: 'start' })
    el?.querySelector<HTMLElement>('input, button:not(:disabled), [tabindex="0"]')?.focus({ preventScroll: true })
  }

  function finish(code: string) {
    if (code === 'blocked_assessment') router.go('practice', 'review')
    else toTask()
  }

  // ---------------------------------------------------------------- one live model per topic

  function reopen(th: LessonThread, block: SceneBlock, at: string) {
    if (applyScene(th, block)) th.sceneAt = at
  }

  const statusLine = $derived(
    tutor.active
      ? t('lesson.status.model', { provider: tutor.active.label })
      : topic
        ? t(data.host === 'web' ? 'lesson.status.web' : 'lesson.status.local')
        : t('lesson.status.none'),
  )

  useHeaderActions(headerActions)

  /** `**term**` in a built-in explanation marks the key term. */
  function parts(s: string): { text: string; strong: boolean }[] {
    return s.split(/\*\*(.+?)\*\*/).map((text, i) => ({ text, strong: i % 2 === 1 }))
  }
</script>

{#snippet headerActions()}
  {#if canCheck || checking}
    <IconButton icon="clipboard-check" label={t('lesson.check.start')} data-testid="check-understanding" onclick={checkUnderstanding} />
  {/if}
  <IconButton icon="notebook-pen" label={t('lesson.notes.open')} aria-expanded={notesOpen} data-testid="open-notes" onclick={() => (notesOpen = !notesOpen)} />
  {#if topic}
    <IconButton icon="history" label={t('lesson.attempts.open')} data-testid="open-attempts" onclick={() => (attemptsOpen = true)} />
  {/if}
  <!-- The knowledge map of this lesson's pack (D-63): built-in topics and generated lessons. -->
  {#if topic || generated}
    <IconButton
      icon="workflow"
      label={t('plan.map.openMap')}
      data-testid="open-map"
      onclick={() => mapStore.open(topic ? packIdOf(topic.id) : (generated?.pack_id ?? ''))}
    />
  {/if}
{/snippet}

{#snippet coreSample()}
  <CoreSampleLine {sample} />
{/snippet}

{#snippet opening()}
  {#if topic && thread}
    {@const th = thread}
    <SceneCard
      {topic}
      thread={th}
      live={landscape.current || th.sceneAt === OPENING}
      at={th.value}
      compact={landscape.current}
      onreopen={() => (th.sceneAt = OPENING)}
      onattach={() => attach('graph')}
      onask={(text) => void ask(text, null)}
      status={topic.id === 'sine' ? coreSample : undefined}
      onenter={sceneTask(th) ? () => void submit(th, topic) : undefined}
    />
  {/if}
{/snippet}

{#snippet sceneCard(block: SceneBlock, at: string)}
  {@const to = sceneTarget(topic?.id ?? null, block)}
  {#if topic && thread && to}
    {@const th = thread}
    {@const live = !landscape.current && th.sceneAt === at}
    <SceneCard
      {topic}
      thread={th}
      {live}
      arrive={arrived === at}
      at={to.value}
      onreopen={() => reopen(th, block, at)}
      onattach={() => attach('graph')}
      onask={(text) => void ask(text, null)}
      onenter={sceneTask(th) ? () => void submit(th, topic) : undefined}
    />
  {/if}
{/snippet}

{#snippet problem(question: ChatMessage | undefined, code: string, partial: boolean)}
  <ChatError
    {code}
    {partial}
    command={signIn}
    {canSwitch}
    canOffline={!!topic}
    disabled={phase !== 'idle'}
    onretry={() => question && void retry(question)}
    onswitch={() => composer?.openModels()}
    onmodels={() => router.go('settings', 'models')}
    onskills={() => router.go('skills')}
    onguided={() => setMode('guided')}
    onfinish={() => finish(code)}
    onoffline={() => question && offlineInstead(question)}
  />
{/snippet}

{#snippet bubble(m: { text: string; attachment?: Attachment }, testid: string)}
  <div class="bubble-wrap">
    {#if m.attachment}
      <p class="sent-attachment" title={m.attachment.text.slice(0, 400)}>
        <Icon name={m.attachment.kind === 'graph' ? 'chart-spline' : m.attachment.kind === 'notes' ? 'notebook-pen' : 'file-text'} />
        <span class="truncate">{m.attachment.label ?? m.attachment.text}</span>
      </p>
    {/if}
    {#if m.text}<p class="bubble" data-testid={testid}>{m.text}</p>{/if}
  </div>
{/snippet}

{#snippet check()}
  <Button variant="quiet" size="sm" icon="clipboard-check" disabled={!canCheck || checking} data-testid="message-check" onclick={checkUnderstanding}>{t('lesson.check.start')}</Button>
{/snippet}

{#snippet practiceCard(th: LessonThread)}
  <!-- Solo turns help off; the check waits until the topic leaves it. -->
  {#if th.practice && th.practice.phase !== 'idle' && !th.solo}
    <MicroCheckCard flow={th.practice} onconnect={() => router.go('settings', 'models')} onreview={() => router.go('practice', 'review')} oncontinue={focusDraft} />
  {/if}
{/snippet}

{#snippet log(th: LessonThread)}
  <!-- Streaming text is not read out piece by piece; the line below says when it is complete. -->
  <div class="log" role="log" aria-live="off" aria-label={t('lesson.log')} data-testid="lesson-log">
    {#each th.messages as m, i (m.id)}
      {#if m.role === 'learner'}
        {@render bubble(m, 'sent-message')}
      {:else if m.reply}
        <TutorMessage reply={m.reply} web={data.host === 'web'} />
      {:else}
        {@const question = th.messages.slice(0, i).findLast((x) => x.role === 'learner')}
        {#snippet failure()}{@render problem(question, m.chat?.code ?? 'internal', !!m.text.trim())}{/snippet}
        <ChatReply
          message={m}
          waiting={flow.stopping ? t('lesson.chat.stopping') : flow.phase === 'consent' ? t('tutor.ask.consent') : t('lesson.chat.thinking')}
          onsave={(text) => saveToNotes(th, text)}
          scene={sceneCard}
          failure={m === lastMessage ? failure : undefined}
          check={m === lastMessage && data.host === 'native' && !th.solo ? check : undefined}
        />
      {/if}
      {#if th.practice?.after === m.id}{@render practiceCard(th)}{/if}
    {/each}
    <!-- Its message is gone (a retry replaces a failed reply): the check goes on at the end. -->
    {#if !th.messages.some((m) => m.id === th.practice?.after)}{@render practiceCard(th)}{/if}

    {#if waiting}
      {@render bubble({ text: waiting }, 'learner-message')}
    {:else if lastMessage?.role === 'learner' && phase === 'idle' && (topic || tutor.active)}
      <!-- Atlas closed, or the topic was left, before the answer came. -->
      {@render problem(lastMessage, 'unanswered', false)}
    {/if}

    {#if own && (waiting || lastMessage?.role === 'learner')}
      {#if data.host === 'web'}
        <p class="note" data-testid="connect-web">{t('lesson.connect.web')}</p>
      {:else}
        <!-- Hides itself once a model is connected and signed in. -->
        <ConnectModel topic onconnected={() => (waiting ? void askWaiting() : lastMessage?.role === 'learner' && void retry(lastMessage))} />
        {#if noModel && tutor.config?.providers.length}
          <!-- Providers exist but none answers now (the active one was removed). -->
          <p class="note">{t('lesson.connect.title')}</p>
          <div><Button data-testid="connect-choose" onclick={() => composer?.openModels()}>{t('lesson.error.switch')}</Button></div>
        {/if}
      {/if}
    {/if}
    {#if waiting && tutor.active && phase === 'idle' && tutor.statusOf() !== 'signIn'}
      <div>
        <Button variant="primary" icon="send" data-testid="own-ask" onclick={() => void askWaiting()}>{t('lesson.chat.answer')}</Button>
      </div>
    {/if}
  </div>
  <p class="sr-only" role="status">{#key announced}{announced ? t('lesson.chat.newAnswer') : ''}{/key}</p>
{/snippet}

<div class="lesson" class:landscape={landscape.current} data-testid="lesson" data-topic={topic?.id ?? 'own'}>
  <PageHeading text={title} hidden />

  <div class="feed" bind:this={feed} {onscroll} inert={notesOpen && narrow.current} data-testid="lesson-feed">
    <div class="col" data-flip bind:this={column}>
      {#if topic && thread && landscape.current}
        <div class="side" data-testid="lesson-side">{@render opening()}</div>
      {/if}
      {#if thread}
        <div class="talk" data-testid={own ? 'own-topic' : undefined}>
          {#if topic}
            <p class="bubble" data-testid="learner-message">{topic.ask}</p>
            <div class="tutor" data-testid="tutor-intro">
              <TutorName />
              <p class="text">
                {#each parts(topic.explain) as part, i (i)}{#if part.strong}<strong>{part.text}</strong>{:else}{part.text}{/if}{/each}
              </p>
              <!-- What to do with the model below: it stays in hand while a task is answered. -->
              <p class="cue" data-testid="scene-cue">{t(`lesson.cue.${topic.id}`)}</p>
            </div>
            {#if !landscape.current}{@render opening()}{/if}
            <Question {topic} {thread} {next} onshift={() => thread && saveWorkingState(thread)} />
          {:else if own && generated}
            <div class="generated" data-testid="generated-lesson">
              <!-- One instance per thread, pack and revision: nothing of another lesson carries over. -->
              {#key `${thread.id}:${generated.pack_id}:${generated.rev}`}
                <GeneratedLesson {thread} item={generated} />
              {/key}
            </div>
          {/if}

          {@render log(thread)}

          {#if chips.length}
            <div class="offline" data-testid="offline-chips">
              <p class="note"><strong>{t('lesson.chat.offline')}</strong> {t('lesson.chat.offlineLine')}
                {#if data.host === 'native'}<button type="button" class="link" onclick={() => router.go('settings', 'models')}>{t('lesson.connect.action')}</button>{/if}
              </p>
              <div class="chips" role="group" aria-label={t('lesson.offline.chips')}>
                {#each chips as c (c.id)}
                  <Button size="sm" data-testid="offline-chip" data-chip={c.id} disabled={phase !== 'idle'} onclick={() => void ask(c.label, null)}>{c.label}</Button>
                {/each}
              </div>
            </div>
          {/if}

          {#if closest.length}
            <div class="tutor">
              <p class="text">{t('lesson.own.closest')}</p>
              <ul class="closest" aria-label={t('lesson.own.closestLabel')}>
                {#each closest as tp (tp.id)}
                  {@const th = content.threads().find((x) => x.topic === tp.id)}
                  {#if th}
                    <li>
                      <button type="button" class="closest-link" data-testid="closest-topic" data-topic={tp.id} onclick={() => router.openThread(th.id)}>
                        <span class="closest-title">{tp.title}</span>
                        <span class="closest-subject">{content.subject(tp.subject).name}</span>
                        <Icon name="arrow-right" />
                      </button>
                    </li>
                  {/if}
                {/each}
              </ul>
            </div>
          {/if}
        </div>
      {:else}
        <Empty title={t('lesson.missing.title')} line={t('lesson.missing.line')} />
      {/if}
    </div>
  </div>

  <div class="footer" bind:offsetHeight={footerH} inert={notesOpen && narrow.current} data-testid="lesson-footer">
    <div class="col" data-flip>
      <div class="jump"><JumpToLatest visible={!scroll.pinned && !!thread?.messages.length} onclick={() => scroll.toEnd({ smooth: true })} /></div>
      {#if thread}
        <Composer
          bind:this={composer}
          bind:input={composerInput}
          {thread}
          {phase}
          stopping={flow.stopping}
          scene={!!topic}
          onsend={send}
          onstop={stop}
          onattach={attach}
          onmodels={() => router.go('settings', 'models')}
          onmode={setMode}
        />
      {/if}
      <p class="status-line">
        <span class="truncate" data-testid="tutor-status">{statusLine}</span>
        {#if planProgress}
          <span class="progress" data-testid="plan-progress">{t('lesson.status.progress', planProgress)}</span>
        {/if}
      </p>
    </div>
  </div>

  {#if thread}
    <NotesPanel bind:open={notesOpen} {thread} {title} oninput={() => thread && saveNote(thread)} onclose={onNotesClosed} onattach={() => attach('notes')} />
  {/if}
</div>

{#if thread}
  <ConsentSheet bind:open={consentOpen} preview={flow.preview} network={flow.network} onallow={onAllow} ondecline={onDecline} />
  {#if practice}
    <ConsentSheet
      bind:open={practiceConsent}
      preview={practice.preview}
      network={practice.network}
      onallow={() => void practice.approve()}
      ondecline={() => {
        practice.decline()
        if (practice.phase === 'idle') focusDraft()
      }}
    />
  {/if}
{/if}

{#if thread && topic}
  <Sheet bind:open={attemptsOpen} title={t('lesson.attempts.title')} description={thread.session?.view.prompt ?? ''}>
    {#if thread.tried.length}
      <ol class="attempts" data-testid="attempts">
        {#each thread.tried as x, i (x.receipt.attempt_id)}
          {@const ok = x.receipt.correct === true}
          <li class:ok>
            <Icon name={ok ? 'check' : 'x'} />
            <span class="choice">{x.answer ? describeAnswer(x.answer, thread.session?.view.input, sceneOf) : t('lesson.attempts.item', { n: i + 1 })}</span>
            <span class="verdict">{ok ? t('lesson.attempts.correct') : t('lesson.attempts.wrong')}</span>
          </li>
        {/each}
      </ol>
    {:else}
      <Empty title={t('lesson.attempts.emptyTitle')} line={t('lesson.attempts.emptyLine')} />
    {/if}
    {#if (thread.session?.view.hints_used ?? 0) > 0}<p class="attempts-note">{t('lesson.attempts.hintUsed')}</p>{/if}
  </Sheet>
{/if}

<style>
  /* The notes panel waits outside the right edge. */
  .lesson {
    position: relative;
    overflow: clip;
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .feed {
    flex: 1;
    min-height: 0;
    overflow-x: clip;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
    /* Focused or revealed items keep a gap to the composer below. */
    scroll-padding-block: var(--space-4);
  }

  .col {
    width: min(var(--content-max), 100% - 2 * var(--page-gutter));
    margin: 0 auto;
  }

  .feed .col {
    padding: var(--space-4) 0 var(--space-6);
  }

  .talk {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }

  /* Conversation: learner on the right, tutor on the left (C1). */
  .bubble {
    align-self: flex-end;
    max-width: min(80%, 560px);
    padding: var(--space-2) var(--space-4);
    border-radius: var(--radius-xl) var(--radius-xl) var(--radius-xs) var(--radius-xl);
    background: var(--selected);
    color: var(--text-strong);
    font-size: var(--text-body);
    line-height: 1.5;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .bubble-wrap {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: var(--space-1);
  }

  .sent-attachment {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: min(80%, 560px);
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
  }

  .sent-attachment :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .tutor {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin-bottom: calc(-1 * var(--space-2));
  }

  .text {
    color: var(--text);
    font-size: var(--text-body);
    line-height: var(--leading-body);
  }

  .text strong {
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
  }

  /* The action cue right above the scene (prototype's "lead"). */
  .cue {
    color: var(--fg-nav);
    font-size: var(--text-lead);
    line-height: 1.55;
  }

  .log {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }

  .log:empty {
    display: none;
  }

  .note {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .note strong {
    color: var(--text);
    font-weight: var(--weight-medium);
  }

  /* The offline script: honest about what it is, with questions it can answer. */
  .offline {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }

  /* Over the end of the feed, above the composer; it takes no height of its own. */
  .jump {
    position: relative;
    height: 0;
  }

  /* Footer: composer and one status line; outside the feed so it never covers it (C5). */
  .footer {
    position: relative;
    flex: none;
    padding: 0 0 var(--space-2);
    background: var(--bg);
  }

  .status-line {
    display: flex;
    justify-content: space-between;
    gap: var(--space-4);
    padding: var(--space-2) var(--space-3) 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .progress {
    flex: none;
  }

  .attempts {
    display: flex;
    flex-direction: column;
  }

  .attempts li {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: 40px;
    border-bottom: var(--border) solid var(--line);
    color: var(--danger);
  }

  .attempts li.ok {
    color: var(--success);
  }

  .attempts :global(.icon) {
    width: var(--icon);
    height: var(--icon);
  }

  .attempts .choice {
    flex: 1;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }

  .attempts .verdict {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .attempts-note {
    margin-top: var(--space-3);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  @media (max-width: 649px) {
    .feed .col {
      padding: var(--space-5) 0 var(--space-6);
    }

    .talk,
    .log {
      gap: var(--space-5);
    }
  }

  /* Short screens: the status line gives its height to the conversation. */
  @media (max-height: 600px) {
    .status-line {
      display: none;
    }

    .footer {
      padding-bottom: var(--space-1);
    }
  }

  /* Landscape phone: scene on the left, sticky; the conversation scrolls on the right (E4). */
  .landscape .feed .col {
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
    align-items: start;
    gap: var(--space-4);
    padding: var(--space-2) 0 var(--space-4);
  }

  .side {
    position: sticky;
    top: var(--space-2);
  }

  /* The expanded lab covers the window, the composer included. */
  .side:has(:global(.stage.expanded)) {
    z-index: 90;
  }

  .landscape .talk,
  .landscape .log {
    gap: var(--space-4);
  }
  /* The learner's own topic: built-in lessons close to it, as links (D-61). */
  .closest {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin-top: var(--space-2);
  }

  .closest-link {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: 100%;
    min-height: 36px;
    padding: 0 10px;
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      border-color var(--dur-fast) var(--ease-out);
  }

  .closest-title {
    font-weight: var(--weight-medium);
  }

  .closest-subject {
    flex: 1;
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .closest-link :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
    color: var(--text-muted);
  }

  @media (hover: hover) {
    .closest-link:hover {
      border-color: var(--control-border-strong);
      background: var(--hover);
    }
  }

  @media (pointer: coarse) {
    .closest-link {
      min-height: var(--hit);
    }
  }
</style>

// Queued message rules: second Enter, 4000-char limit, attachments, take back, saved draft
// (16 KB limit), UI markup and screen reader link, topic change and topic deletion.
import { render } from 'svelte/server'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { ChatReply, ChatRequest } from '../../lib/bridge/chat'
import type { TutorConfig, TutorPort } from '../../lib/bridge/tutor'
import type { Message } from '../../lib/bridge/wire'
import { data } from '../../lib/data/app.svelte'
import { freshData } from '../../lib/data/core.fixture'
import { tutor } from '../../lib/data/tutor.svelte'
import { toast } from '../../lib/ui/toast.svelte'
import Composer from './Composer.svelte'
import ConversationList from './ConversationList.svelte'
import { MAX_MESSAGE } from './chat.svelte'
import type { LessonPage } from './lesson-page.svelte'
import { LessonTalk } from './lesson-talk.svelte'
import { Portions } from './portions.svelte'
import { MAX_SAVED_DRAFT_BYTES, clipBytes, combinedLength, enqueueDraft, restoreQueued, savedDraft } from './queue'
import { replyStateOf, resetReplyStates, stopReplies } from './replies'
import { flush, loadOwn, saveWorkingState } from './session'
import { LessonThread, lessonThread, resetLessonThreads } from './state.svelte'

vi.stubGlobal('cancelAnimationFrame', () => undefined)

const flushMicrotasks = async () => {
  for (let i = 0; i < 8; i++) await Promise.resolve()
}

interface PendingCall {
  request: ChatRequest
  finish: (r: ChatReply) => void
}

function stored(id: string, kind: 'learner' | 'tutor', body: string, attachment: unknown): Message {
  return { id, thread_id: 't', ordinal: 1, kind, body, attachment, status: 'complete', attempt_id: null, created_utc: 1 }
}

function finishValid(c: PendingCall, text: string) {
  c.finish({
    route: 'finished',
    code: 'valid',
    stored: true,
    messages: [
      stored(`${c.request.request_id}.q`, 'learner', c.request.message, { mode: c.request.mode }),
      stored(`${c.request.request_id}.a`, 'tutor', text, { mode: c.request.mode, model_label: 'Local · m', visuals: [], context_summary: null }),
    ],
  })
}

async function setupLiveTutor() {
  const calls: PendingCall[] = []
  const cancelled: string[] = []
  const config: TutorConfig = {
    providers: [{ id: 'p1', kind: 'ollama', label: 'Local', endpoint: 'http://localhost', model: 'm', effort: null, needs_key: false, has_key: false, local: true, cli: false }],
    slots: { cheap: 'p1', deep: null, fallback: null },
    active: 'p1',
    kinds: [],
    claude_ready: false,
    proxy_set: false,
  } as unknown as TutorConfig
  const port = {
    host: 'native',
    configGet: async () => config,
    skillsGet: async () => [],
    generatedList: async () => [],
    chatSend: (request: ChatRequest) => new Promise<ChatReply>((finish) => calls.push({ request, finish })),
    chatCancel: async (r: { request_id: string }) => void cancelled.push(r.request_id),
    chatReady: async () => undefined,
  } as unknown as TutorPort
  await tutor.use(port)
  return { calls, cancelled }
}

function fakePage(thread: LessonThread) {
  const focusDraft = vi.fn()
  const keepFocus = vi.fn()
  const readAnswer = vi.fn(async () => undefined)
  const follow = vi.fn(async () => undefined)
  const page = {
    thread,
    topic: undefined,
    own: null,
    focusDraft,
    keepFocus,
    readAnswer,
    follow,
    arrived: '',
    portions: new Portions(),
  }
  return page as unknown as LessonPage & {
    thread: LessonThread
    focusDraft: ReturnType<typeof vi.fn>
    keepFocus: ReturnType<typeof vi.fn>
    readAnswer: ReturnType<typeof vi.fn>
    follow: ReturnType<typeof vi.fn>
  }
}

describe('queue helpers: second Enter, limit, attachments, take back, 16 KB draft', () => {
  it('appends on second Enter with a blank line and keeps sendable attachments only', () => {
    const th = new LessonThread('q-1', null)
    th.draft = 'First question'
    th.attachment = { kind: 'notes', text: 'important note' }
    expect(enqueueDraft(th)).toBe(true)
    expect(th.queued).toEqual({ text: 'First question', attachment: { kind: 'notes', text: 'important note' } })
    expect(th.draft).toBe('')
    expect(th.attachment).toBeNull()

    // Blank attachment is not taken (normal send ignores it).
    th.draft = 'Second part'
    th.attachment = { kind: 'excerpt', text: '  \f  ' }
    expect(enqueueDraft(th)).toBe(true)
    expect(th.queued).toEqual({ text: 'First question\n\nSecond part', attachment: { kind: 'notes', text: 'important note' } })
    expect(th.draft).toBe('')
    expect(th.attachment).toEqual({ kind: 'excerpt', text: '  \f  ' })
  })

  it('enforces the 4000-character limit on queue + field together (code points)', () => {
    const th = new LessonThread('q-limit', null)
    th.draft = '😀'.repeat(MAX_MESSAGE + 1)
    expect(enqueueDraft(th)).toBe(false)
    expect(th.queued).toBeNull()

    th.draft = 'a'.repeat(3997)
    expect(enqueueDraft(th)).toBe(true)

    // 3997 + "\n\n" (2) + 2 = 4001 -> over limit, Enter does nothing.
    th.draft = 'bc'
    expect(combinedLength(th.queued, th.draft)).toBe(4001)
    expect(enqueueDraft(th)).toBe(false)
    expect(th.queued?.text).toBe('a'.repeat(3997))
    expect(th.draft).toBe('bc')

    // 3997 + "\n\n" (2) + 1 = 4000 -> exact fit.
    th.draft = 'b'
    expect(combinedLength(th.queued, th.draft)).toBe(4000)
    expect(enqueueDraft(th)).toBe(true)
    expect(th.queued?.text).toBe(`${'a'.repeat(3997)}\n\nb`)
    expect(th.draft).toBe('')
  })

  it('restores queued text before typed draft (blank line between) with attachment', () => {
    const th = new LessonThread('q-back', null)
    const attachment = { kind: 'graph', text: 'm = 2' } as const
    th.draft = 'Already typed'
    restoreQueued(th, { text: 'Queued text', attachment })
    expect(th.draft).toBe('Queued text\n\nAlready typed')
    expect(th.attachment).toEqual(attachment)

    const empty = new LessonThread('q-back-empty', null)
    restoreQueued(empty, { text: 'Only queued', attachment: null })
    expect(empty.draft).toBe('Only queued')
  })

  it('clips saved draft to 16 KB on whole code points', () => {
    const big = '😀'.repeat(5000) // 20,000 UTF-8 bytes
    const clipped = clipBytes(big)
    expect(new TextEncoder().encode(clipped).length).toBeLessThanOrEqual(MAX_SAVED_DRAFT_BYTES)
    expect([...clipped].every((ch) => ch === '😀')).toBe(true)
    expect([...clipped].length).toBe(MAX_SAVED_DRAFT_BYTES / 4)
  })
})

describe('queued bubble and composer markup', () => {
  it('renders the queued bubble at the end of the talk with caption linked for screen readers', () => {
    const thread = new LessonThread('t-ui', null)
    thread.messages = [
      { id: 'm.q', role: 'learner', text: 'First' },
      { id: 'm.a', role: 'tutor', text: 'Thinking…', chat: { state: 'streaming', code: null, label: null, visuals: [], summary: null, truncated: false } },
    ]
    thread.queued = { text: 'Wait for me', attachment: { kind: 'notes', text: 'my note' } }
    const talk = {
      flow: { stopping: false },
      waits: false,
      lastMessage: thread.messages[1],
      waiting: null,
      phase: 'streaming',
      announced: 0,
      canCheck: false,
      checking: false,
      noModel: false,
      takeBack: () => undefined,
    }
    const page = { talk, topic: undefined, own: undefined, portions: new Portions() } as unknown as LessonPage
    const html = render(ConversationList, { props: { page, thread } }).body

    expect(html).toContain('data-testid="queued"')
    expect(html).toContain('Wait for me')
    expect(html).toContain('my note')
    expect(html).toContain('Sends after this answer')
    expect(html).toContain('data-testid="queued-back"')
    expect(html).toContain('aria-label="Take back"')

    const described = /class="bubble[^"]*"[^>]*aria-describedby="([^"]+)"/.exec(html)?.[1]
    expect(described).toBeTruthy()
    expect(html).toContain(`id="${described}">Sends after this answer</span>`)
    // Queued bubble appears after the streaming tutor reply at the end of the talk.
    expect(html.indexOf('data-testid="queued"')).toBeGreaterThan(html.indexOf('Thinking…'))
  })

  it('shows over-limit state in Composer for queue + field together and keeps Stop without a new button', () => {
    const thread = new LessonThread('t-comp', null)
    thread.queued = { text: 'a'.repeat(3998), attachment: null }
    thread.draft = 'bc' // 3998 + 2 + 2 = 4002 -> 2 over
    const html = render(Composer, {
      props: {
        thread,
        phase: 'streaming',
        stopping: false,
        onsend: () => undefined,
        onstop: () => undefined,
        onattach: () => undefined,
        onmodels: () => undefined,
        onmode: () => undefined,
        scene: false,
      },
    }).body

    expect(html).toContain('data-testid="composer-counter"')
    expect(html).toContain('2 characters over the limit')
    expect(html).toContain('The message is too long to send.')
    expect(html).toContain('data-testid="composer-stop"')
    expect(html).not.toContain('data-testid="composer-send"')
  })
})

describe('LessonTalk integration: take back, topic change, topic deletion, saved draft', () => {
  let seq = 0
  beforeEach(async () => {
    resetLessonThreads()
    resetReplyStates()
    await stopReplies()
    await freshData()
  })

  it('takeBack puts queued text before typed text, restores attachment, and focuses composer', async () => {
    const th = new LessonThread(`u-tb-${++seq}`, null)
    const page = fakePage(th)
    const talk = new LessonTalk(page)
    const attachment = { kind: 'notes', text: 'note 1' } as const
    th.queued = { text: 'Queued', attachment }
    th.draft = 'Typed'

    talk.takeBack()

    expect(th.queued).toBeNull()
    expect(th.draft).toBe('Queued\n\nTyped')
    expect(th.attachment).toEqual(attachment)
    expect(page.focusDraft).toHaveBeenCalledTimes(1)
  })

  it('sends queued message after leaving the topic, clears saved draft, and restores cleanly on return', async () => {
    const { calls } = await setupLiveTutor()
    const idA = `u-bg-a-${++seq}`
    const idB = `u-bg-b-${++seq}`
    await data.createOwn(idA, 'Topic A')
    await data.createOwn(idB, 'Topic B')
    const thA = lessonThread(idA, null)
    const thB = lessonThread(idB, null)
    await loadOwn(thA)
    await loadOwn(thB)

    const page = fakePage(thA)
    const talk = new LessonTalk(page)

    // Send message 1 on Topic A.
    thA.draft = 'First on A'
    talk.send()
    await flushMicrotasks()
    expect(calls).toHaveLength(1)
    expect(talk.flow.phase).toBe('sending')

    // Queue message 2 while reply 1 runs, and type an extra draft.
    thA.draft = 'Queued on A'
    talk.send()
    expect(thA.queued?.text).toBe('Queued on A')
    thA.draft = 'Still typing'
    saveWorkingState(thA)
    flush(thA)
    await flushMicrotasks()
    expect((await data.refresh(idA)).state?.draft).toBe('Queued on A\n\nStill typing')

    // Leave Topic A for Topic B while reply 1 is still running.
    page.thread = thB
    finishValid(calls[0], 'Reply 1 on A')
    await flushMicrotasks()

    // Queued message leaves without the screen; reply state goes back to answering; saved draft drops it.
    expect(calls).toHaveLength(2)
    expect(calls[1].request.message).toBe('Queued on A')
    expect(thA.queued).toBeNull()
    expect(thA.draft).toBe('Still typing')
    expect(replyStateOf(idA)).toBe('answering')
    expect((await data.refresh(idA)).state?.draft).toBe('Still typing')
    expect(page.focusDraft).not.toHaveBeenCalled()

    // Reply 2 completes while still on Topic B.
    finishValid(calls[1], 'Reply 2 on A')
    await flushMicrotasks()
    expect(replyStateOf(idA)).toBe('new')

    // Coming back to Topic A shows both turns and no stale queue.
    const back = lessonThread(idA, null)
    expect(back).toBe(thA)
    expect(back.queued).toBeNull()
    expect(back.messages.map((m) => [m.role, m.text])).toEqual([
      ['learner', 'First on A'],
      ['tutor', 'Reply 1 on A'],
      ['learner', 'Queued on A'],
      ['tutor', 'Reply 2 on A'],
    ])
  })

  it('sends nothing if the topic is deleted while the reply runs', async () => {
    const { calls } = await setupLiveTutor()
    const id = `u-del-${++seq}`
    await data.createOwn(id, 'Doomed')
    const th = lessonThread(id, null)
    await loadOwn(th)

    const page = fakePage(th)
    const talk = new LessonTalk(page)
    th.draft = 'First'
    talk.send()
    await flushMicrotasks()
    expect(calls).toHaveLength(1)

    th.draft = 'Queued for doomed'
    talk.send()
    expect(th.queued?.text).toBe('Queued for doomed')

    await data.deleteThread(id)
    finishValid(calls[0], 'Late reply')
    await flushMicrotasks()

    expect(calls).toHaveLength(1)
    expect(th.queued).toBeNull()
  })

  it('gives back the message and the queued one in order when Stop comes before the host took them', async () => {
    const { calls } = await setupLiveTutor()
    const id = `u-early-${++seq}`
    await data.createOwn(id, 'Early')
    const th = lessonThread(id, null)
    await loadOwn(th)
    const talk = new LessonTalk(fakePage(th))
    const attachment = { kind: 'notes', text: 'note 1' } as const
    th.draft = 'First'
    th.attachment = attachment
    talk.send()
    await flushMicrotasks()
    th.draft = 'Second'
    talk.send()
    talk.flow.stop()
    calls[0].finish({ route: 'unavailable', code: 'cancelled', stored: false, messages: [] } as unknown as ChatReply)
    await flushMicrotasks()

    expect(calls).toHaveLength(1)
    expect(th.queued).toBeNull()
    expect(th.messages).toEqual([])
    expect(th.draft).toBe('First\n\nSecond')
    expect(th.attachment).toEqual(attachment)
  })

  it('keeps the queued message in the composer when the deletion of the topic is undone', async () => {
    const { calls } = await setupLiveTutor()
    const id = `u-undo-${++seq}`
    await data.createOwn(id, 'Kept')
    const th = lessonThread(id, null)
    await loadOwn(th)
    const talk = new LessonTalk(fakePage(th))
    th.draft = 'First'
    talk.send()
    await flushMicrotasks()
    th.draft = 'Second'
    talk.send()
    const archive = (archived: boolean) => {
      data.threads = data.threads.map((x) => (x.id === id ? { ...x, archived } : x))
    }
    archive(true)
    talk.flow.stop()
    finishValid(calls[0], 'Late reply')
    await flushMicrotasks()
    archive(false)

    expect(calls).toHaveLength(1)
    expect(th.queued).toBeNull()
    expect(th.draft).toBe('Second')
  })

  it('offers Undo for an attachment that gives way to another one', () => {
    const th = new LessonThread(`u-two-${++seq}`, null)
    th.queued = { text: 'Queued', attachment: { kind: 'notes', text: 'old' } }
    th.draft = 'More'
    th.attachment = { kind: 'notes', text: 'new' }
    const shown = vi.spyOn(toast, 'show')
    expect(enqueueDraft(th)).toBe(true)
    expect(th.queued.attachment?.text).toBe('new')
    shown.mock.lastCall?.[1]?.action?.run()
    expect(th.queued.attachment?.text).toBe('old')
    shown.mockRestore()
  })

  it('saves queue + field as draft across a window restart without auto-sending, within 16 KB', async () => {
    const id = `u-save-${++seq}`
    await data.createOwn(id, 'Restart')
    const th = lessonThread(id, null)
    await loadOwn(th)

    th.queued = { text: 'Waiting part', attachment: null }
    th.draft = 'Typed part'
    saveWorkingState(th)
    flush(th)
    await flushMicrotasks()

    // Simulate a window restart: fresh LessonThread reads the saved draft into the composer.
    resetLessonThreads()
    const reopened = lessonThread(id, null)
    await loadOwn(reopened)
    expect(reopened.draft).toBe('Waiting part\n\nTyped part')
    expect(reopened.queued).toBeNull()

    // Over 16 KB combined draft is clipped cleanly so the store accepts it.
    reopened.queued = { text: 'я'.repeat(4000), attachment: null }
    reopened.draft = '😀'.repeat(3000)
    expect(new TextEncoder().encode(savedDraft(reopened)).length).toBeLessThanOrEqual(MAX_SAVED_DRAFT_BYTES)
    saveWorkingState(reopened)
    flush(reopened)
    await flushMicrotasks()
    const storedDraft = (await data.refresh(id)).state?.draft ?? ''
    expect(storedDraft.length).toBeGreaterThan(0)
    expect(new TextEncoder().encode(storedDraft).length).toBeLessThanOrEqual(MAX_SAVED_DRAFT_BYTES)
  })
})

// The chat's state: streaming, Stop against the end of a reply, refusals and Retry.
import { render } from 'svelte/server'
import { describe, expect, it, vi } from 'vitest'
import type { ChatEvent, ChatReply, ChatRequest, VisualBlock } from '../../lib/bridge/chat'
import type { TutorPort } from '../../lib/bridge/tutor'
import type { Message } from '../../lib/bridge/wire'
import ChatReplyView from './ChatReply.svelte'
import { ChatFlow, clip, historyBefore, printable } from './chat.svelte'
import { enqueueDraft } from './queue'
import { LessonThread, chatOf, type ChatMessage, type QueuedMessage } from './state.svelte'

vi.stubGlobal('cancelAnimationFrame', () => undefined)

type Emit = (e: ChatEvent) => void
interface Call {
  request: ChatRequest
  emit: Emit
  finish: (r: ChatReply) => void
  fail: (e: unknown) => void
}

const summary = { provider: 'ollama', provider_label: 'Local', model: 'm', mode: 'explain', history_turns: 0, sent_chars: 1, attachment: null, scene: false, input_tokens: 3, output_tokens: 5, cost: { kind: 'local' } } as never
const done = (seq: number, text: string): ChatEvent => ({ kind: 'done', seq, text, visuals: [], truncated: false, provider_label: 'Local', model: 'm', meter: {} as never, context_summary: summary })

function stored(id: string, kind: 'learner' | 'tutor', body: string, attachment: unknown, status: 'complete' | 'interrupted' = 'complete'): Message {
  return { id, thread_id: 't', ordinal: 1, kind, body, attachment, status, attempt_id: null, created_utc: 1 }
}

function setup() {
  const calls: Call[] = []
  const cancelled: string[] = []
  const coming: ChatRequest[] = []
  const open = (list: Call[], request: ChatRequest, emit: Emit) =>
    new Promise<ChatReply>((finish, fail) => list.push({ request, emit, finish, fail }))
  const port = {
    chatSend: (r: ChatRequest, e: Emit) => open(calls, r, e),
    chatCancel: async (r: { request_id: string }) => void cancelled.push(r.request_id),
    chatReady: async (r: ChatRequest) => void coming.push(r),
  } as unknown as TutorPort
  const onsent = vi.fn()
  const onended = vi.fn()
  const onvisual = vi.fn()
  const onrestart = vi.fn()
  const onwithdrawn = vi.fn()
  const flow = new ChatFlow({ port: () => port, locale: () => 'en', title: () => 'Atoms', scene: () => null, onsent, onended, onvisual, onrestart, onwithdrawn })
  const th = new LessonThread('t', null)
  const end = (c: Call, code: string, text: string) =>
    c.finish({
      route: 'finished',
      code,
      stored: true,
      messages: [
        stored(`${c.request.request_id}.q`, 'learner', c.request.message, { mode: 'explain' }),
        stored(`${c.request.request_id}.a`, 'tutor', text, { mode: 'explain', model_label: 'Local · m', visuals: [], context_summary: summary, ...(code === 'valid' ? {} : { code }) }, code === 'valid' ? 'complete' : 'interrupted'),
      ],
    })
  return { port, calls, cancelled, coming, flow, th, onsent, onended, onvisual, onrestart, onwithdrawn, end }
}

describe('ChatFlow', () => {
  it('says once that a message is coming, with the request that would be sent', async () => {
    const x = setup()
    x.flow.typing(x.th, ' ', null, 0)
    expect(x.coming).toEqual([])
    x.flow.typing(x.th, 'W', null, 0)
    x.flow.typing(x.th, 'Why', null, 59_000)
    expect(x.coming).toHaveLength(1)
    // Still typing a minute later, and in another mode.
    x.flow.typing(x.th, 'Why is', null, 60_000)
    x.th.mode = 'guided'
    x.flow.typing(x.th, 'Why is it', null, 60_001)
    expect(x.coming.map((r) => r.mode)).toEqual(['explain', 'explain', 'guided'])
    expect(x.th.messages).toEqual([])
    void x.flow.send(x.th, 'Why is it')
    const { request_id: _a, ...sent } = x.calls[0].request
    const { request_id: _b, ...said } = x.coming[2]
    expect(said).toEqual(sent)
    // Nothing is said while a reply runs.
    x.flow.typing(x.th, 'And', null, 200_000)
    expect(x.coming).toHaveLength(3)
  })

  it('shows the question at once and streams the reply into one message', async () => {
    const x = setup()
    const sent = x.flow.send(x.th, '  What is an atom?  ')
    expect(x.th.messages.map((m) => [m.role, m.text])).toEqual([['learner', 'What is an atom?'], ['tutor', '']])
    expect(x.flow.phase).toBe('sending')
    const c = x.calls[0]
    expect(c.request).toMatchObject({ thread_id: 't', topic_title: 'Atoms', mode: 'explain', ui_locale: 'en', message: 'What is an atom?', history: [] })
    const id = x.th.messages[1].id
    expect(id).toBe(`${c.request.request_id}.a`)
    c.emit({ kind: 'delta', seq: 1, text: 'A small ' })
    expect(x.flow.phase).toBe('streaming')
    c.emit({ kind: 'delta', seq: 2, text: 'thing' })
    c.emit({ kind: 'delta', seq: 2, text: 'twice' })
    expect(x.th.messages[1].text).toBe('A small thing')
    c.emit(done(3, 'A small thing'))
    c.emit({ kind: 'delta', seq: 4, text: ' late' })
    x.end(c, 'valid', 'A small thing')
    await sent
    expect(x.flow.phase).toBe('idle')
    expect(x.th.messages[1]).toMatchObject({ id, text: 'A small thing', chat: { state: 'done', code: null, label: 'Local · m' } })
    expect(x.onsent).toHaveBeenCalledTimes(1)
    expect(x.onended).toHaveBeenCalledTimes(1)
  })

  it('takes one message at a time and no empty one', async () => {
    const x = setup()
    expect(await x.flow.send(x.th, '   ')).toBe(false)
    void x.flow.send(x.th, 'one')
    expect(await x.flow.send(x.th, 'two')).toBe(false)
    expect(x.calls).toHaveLength(1)
  })

  it('reports each visual once, with its place', async () => {
    const x = setup()
    const sent = x.flow.send(x.th, 'plot')
    const block: VisualBlock = { kind: 'svg', title: 'a', svg: '<svg/>' }
    x.calls[0].emit({ kind: 'visual', seq: 1, at: 0, block })
    expect(x.onvisual).toHaveBeenCalledTimes(1)
    expect(x.onvisual.mock.calls[0][3]).toBe(0)
    const id = x.calls[0].request.request_id
    x.calls[0].finish({
      route: 'finished', code: 'valid', stored: true,
      messages: [stored(`${id}.a`, 'tutor', 'hi', { model_label: 'L', visuals: [{ at: 0, block }], context_summary: summary })],
    })
    await sent
    expect(x.onvisual).toHaveBeenCalledTimes(1)
    expect(x.th.messages[1].chat?.visuals).toHaveLength(1)
  })

  it('Stop while streaming keeps the text and ends as interrupted', async () => {
    const x = setup()
    const sent = x.flow.send(x.th, 'q')
    x.calls[0].emit({ kind: 'delta', seq: 1, text: 'part' })
    x.flow.stop()
    x.flow.stop()
    expect(x.cancelled).toHaveLength(1)
    expect(x.flow.stopping).toBe(true)
    x.calls[0].emit({ kind: 'error', seq: 2, code: 'cancelled', detail_key: '', partial_text: 'part' })
    x.end(x.calls[0], 'cancelled', 'part')
    await sent
    expect(x.th.messages[1]).toMatchObject({ text: 'part', chat: { state: 'interrupted', code: 'cancelled' } })
    expect(x.flow.stopping).toBe(false)
  })

  it('Stop that meets the end leaves a complete reply complete', async () => {
    const x = setup()
    const sent = x.flow.send(x.th, 'q')
    x.calls[0].emit({ kind: 'delta', seq: 1, text: 'all' })
    x.calls[0].emit(done(2, 'all'))
    x.flow.stop()
    x.end(x.calls[0], 'valid', 'all')
    await sent
    expect(x.th.messages[1].chat).toMatchObject({ state: 'done', code: null })
  })

  it('Stop before the host started the request is sent again with the first event', async () => {
    const x = setup()
    void x.flow.send(x.th, 'q')
    x.flow.stop()
    expect(x.cancelled).toHaveLength(1)
    x.calls[0].emit({ kind: 'delta', seq: 1, text: 'x' })
    x.calls[0].emit({ kind: 'delta', seq: 2, text: 'y' })
    expect(x.cancelled).toHaveLength(2)
  })

  it('answers one message in another mode, its Retry too, and keeps the thread\'s', async () => {
    const x = setup()
    x.th.mode = 'guided'
    const sent = x.flow.send(x.th, 'Just explain', null, 'explain')
    expect(x.calls[0].request.mode).toBe('explain')
    x.calls[0].finish({ route: 'unavailable', code: 'missing_key' })
    await sent
    void x.flow.retry(x.th, x.th.messages[0])
    expect(x.calls[1].request.mode).toBe('explain')
    x.end(x.calls[1], 'valid', 'Because.')
    await Promise.resolve()
    expect(x.th.mode).toBe('guided')
    void x.flow.send(x.th, 'next')
    expect(x.calls.at(-1)?.request.mode).toBe('guided')
  })

  it('Stop before the host took the message hands it back with its attachment', async () => {
    const x = setup()
    const attachment = { kind: 'notes', text: 'my note' } as const
    const sent = x.flow.send(x.th, 'Why?', attachment)
    x.flow.stop()
    x.calls[0].finish({ route: 'unavailable', code: 'cancelled' })
    await sent
    expect(x.flow.phase).toBe('idle')
    expect(x.th.messages).toEqual([])
    expect(x.cancelled).toHaveLength(1)
    expect(x.onwithdrawn).toHaveBeenCalledTimes(1)
    expect(x.onwithdrawn.mock.calls[0][1]).toMatchObject({ text: 'Why?', attachment })
  })

  it('leaves out control characters the host refuses', () => {
    expect(printable('a\f\u001b[31mb\u0085\n\tc\r\u007f é')).toBe('a[31mb\n\tc\r é')
    const x = setup()
    void x.flow.send(x.th, 'Page\fone', { kind: 'excerpt', text: 'x\fy', label: 'a.txt' })
    expect(x.calls[0].request).toMatchObject({ message: 'Pageone', attachment: { kind: 'excerpt', text: 'xy', label: 'a.txt' } })
  })

  it('a refusal keeps the question with the reason; Retry replaces the empty reply', async () => {
    const x = setup()
    const sent = x.flow.send(x.th, 'q')
    x.calls[0].finish({ route: 'unavailable', code: 'missing_key' })
    await sent
    expect(x.th.messages[0].unsent).toBe(true)
    expect(x.th.messages[1].chat).toMatchObject({ state: 'failed', code: 'missing_key' })
    expect(x.onsent).not.toHaveBeenCalled()
    const again = x.flow.retry(x.th, x.th.messages[0])
    expect(x.th.messages).toHaveLength(2)
    expect(x.calls[1].request.message).toBe('q')
    expect(x.calls[1].request.request_id).not.toBe(x.calls[0].request.request_id)
    x.calls[1].emit({ kind: 'delta', seq: 1, text: 'ok' })
    expect(x.th.messages[0].unsent).toBeUndefined()
    x.end(x.calls[1], 'valid', 'ok')
    await again
    expect(x.th.messages.map((m) => m.text)).toEqual(['q', 'ok'])
  })

  it('Retry after a partial reply keeps the partial text', async () => {
    const x = setup()
    const sent = x.flow.send(x.th, 'q')
    x.calls[0].emit({ kind: 'delta', seq: 1, text: 'half' })
    x.end(x.calls[0], 'timed_out_total', 'half')
    await sent
    expect(x.th.messages[1].chat).toMatchObject({ state: 'failed', code: 'timed_out_total' })
    void x.flow.retry(x.th, x.th.messages[0])
    expect(x.th.messages.map((m) => m.text)).toEqual(['q', 'half', ''])
  })

  it('a call that breaks after the first word ends the reply, not the message', async () => {
    const x = setup()
    const sent = x.flow.send(x.th, 'q')
    x.calls[0].emit({ kind: 'delta', seq: 1, text: 'half' })
    x.calls[0].fail({ code: 'internal', message: 'x', retryable: true })
    await sent
    expect(x.th.messages[0].unsent).toBeUndefined()
    expect(x.th.messages[1]).toMatchObject({ text: 'half', chat: { state: 'failed', code: 'internal' } })
  })

  it('history: words before the question, nothing unsent, the first message and the latest 16 turns', () => {
    const many: ChatMessage[] = Array.from({ length: 20 }, (_, i) => ({ id: `m${i}`, role: i % 2 ? 'tutor' : 'learner', text: `t${i}` }))
    many[18].unsent = true
    many[19].text = ' '
    const q: ChatMessage = { id: 'q', role: 'learner', text: 'now' }
    const h = historyBefore([...many, q, { id: 'z', role: 'tutor', text: 'after' }], q)
    expect(h).toHaveLength(17)
    expect([h[0].text, h[1].text, h.at(-1)?.text]).toEqual(['t0', 't2', 't17'])
  })

  it('history: the first message is not sent twice, and none is added to a short thread', () => {
    const q: ChatMessage = { id: 'q', role: 'learner', text: 'now' }
    const talk = (n: number): ChatMessage[] => Array.from({ length: n }, (_, i) => ({ id: `m${i}`, role: i % 2 ? 'tutor' : 'learner', text: `t${i}` }))
    expect(historyBefore([q], q)).toEqual([])
    for (const n of [1, 16, 17]) expect(historyBefore([...talk(n), q], q).map((t) => t.text)).toEqual(talk(n).map((m) => m.text))
  })

  it('clip counts characters and keeps pairs whole', () => {
    expect(clip('😀😀😀', 2)).toBe('😀😀')
    expect(clip('ab', 2)).toBe('ab')
  })

  it('restart in the middle clears text and keeps the same reply bubble in waiting state', async () => {
    const x = setup()
    const sent = x.flow.send(x.th, 'q')
    const c = x.calls[0]
    const reply = x.th.messages[1]
    c.emit({ kind: 'delta', seq: 1, text: 'first draft ' })
    c.emit({ kind: 'delta', seq: 2, text: 'broken' })
    expect(reply.text).toBe('first draft broken')
    expect(x.flow.phase).toBe('streaming')

    c.emit({ kind: 'restart', seq: 3 })
    expect(x.th.messages).toHaveLength(2)
    expect(x.th.messages[1]).toBe(reply)
    expect(reply.text).toBe('')
    expect(reply.chat?.state).toBe('sending')
    expect(x.flow.phase).toBe('sending')
    expect(x.onrestart).toHaveBeenCalledTimes(1)
    expect(x.onended).not.toHaveBeenCalled()

    c.emit({ kind: 'delta', seq: 4, text: 'clean answer' })
    expect(x.flow.phase).toBe('streaming')
    c.emit(done(5, 'clean answer'))
    x.end(c, 'valid', 'clean answer')
    await sent
    expect(reply.text).toBe('clean answer')
    expect(x.onended).toHaveBeenCalledTimes(1)
  })

  it('restart after a visual clears visuals and notifies onrestart', async () => {
    const x = setup()
    const sent = x.flow.send(x.th, 'draw')
    const c = x.calls[0]
    const block: VisualBlock = { kind: 'svg', title: 'old', svg: '<svg/>' }
    c.emit({ kind: 'delta', seq: 1, text: 'See:' })
    c.emit({ kind: 'visual', seq: 2, at: 4, block })
    expect(x.th.messages[1].chat?.visuals).toHaveLength(1)

    c.emit({ kind: 'restart', seq: 3 })
    expect(x.th.messages[1].text).toBe('')
    expect(x.th.messages[1].chat?.visuals).toEqual([])
    expect(x.onrestart).toHaveBeenCalledTimes(1)

    const fresh: VisualBlock = { kind: 'failed' }
    c.emit({ kind: 'delta', seq: 4, text: 'New:' })
    c.emit({ kind: 'visual', seq: 5, at: 4, block: fresh })
    expect(x.th.messages[1].chat?.visuals).toEqual([{ at: 4, block: fresh }])
    const id = c.request.request_id
    c.finish({
      route: 'finished',
      code: 'valid',
      stored: true,
      messages: [stored(`${id}.a`, 'tutor', 'New:', { model_label: 'L', visuals: [{ at: 4, block: fresh }], context_summary: summary })],
    })
    await sent
    expect(x.th.messages[1].chat?.visuals).toEqual([{ at: 4, block: fresh, index: 0 }])
  })

  it('late restart after stop does nothing', async () => {
    const x = setup()
    const sent = x.flow.send(x.th, 'q')
    const c = x.calls[0]
    c.emit({ kind: 'delta', seq: 1, text: 'partial' })
    x.flow.stop()
    c.emit({ kind: 'restart', seq: 2 })
    c.emit({ kind: 'delta', seq: 3, text: 'again' })
    expect(x.th.messages[1].text).toBe('partial')
    expect(x.onrestart).not.toHaveBeenCalled()

    c.emit({ kind: 'error', seq: 4, code: 'cancelled', detail_key: '', partial_text: 'partial' })
    c.emit({ kind: 'restart', seq: 5 })
    x.end(c, 'cancelled', 'partial')
    await sent
    expect(x.th.messages[1]).toMatchObject({ text: 'partial', chat: { state: 'interrupted', code: 'cancelled' } })
  })

  it('restart with a kept prefix replays prefix delta and visual cleanly', async () => {
    const x = setup()
    const sent = x.flow.send(x.th, 'q')
    const c = x.calls[0]
    const plot: VisualBlock = { kind: 'svg', title: 'kept', svg: '<svg/>' }
    c.emit({ kind: 'delta', seq: 1, text: 'Intro. ' })
    c.emit({ kind: 'visual', seq: 2, at: 7, block: plot })
    c.emit({ kind: 'delta', seq: 3, text: 'bad tail' })

    c.emit({ kind: 'restart', seq: 4 })
    c.emit({ kind: 'delta', seq: 5, text: 'Intro. ' })
    c.emit({ kind: 'visual', seq: 6, at: 7, block: plot })
    c.emit({ kind: 'delta', seq: 7, text: 'good tail' })
    c.emit(done(8, 'Intro. good tail'))
    const id = c.request.request_id
    c.finish({
      route: 'finished',
      code: 'valid',
      stored: true,
      messages: [stored(`${id}.a`, 'tutor', 'Intro. good tail', { model_label: 'L', visuals: [{ at: 7, block: plot }], context_summary: summary })],
    })
    await sent
    expect(x.th.messages[1].text).toBe('Intro. good tail')
    expect(x.th.messages[1].chat?.visuals).toEqual([{ at: 7, block: plot, index: 0 }])
  })

  it('tracks proxy_ignored from the error event and keeps it across stored reply', async () => {
    const x = setup()
    const sent = x.flow.send(x.th, 'q')
    const c = x.calls[0]
    c.emit({ kind: 'error', seq: 1, code: 'network_unreachable', detail_key: '', partial_text: '', proxy_ignored: true })
    expect(x.th.messages[1].chat?.proxyIgnored).toBe(true)
    x.end(c, 'network_unreachable', '')
    await sent
    expect(x.th.messages[1].chat).toMatchObject({ state: 'failed', code: 'network_unreachable', proxyIgnored: true })
  })

  it('treats absent or false proxy_ignored as not set', async () => {
    const x = setup()
    const sent = x.flow.send(x.th, 'q')
    const c = x.calls[0]
    c.emit({ kind: 'error', seq: 1, code: 'network_unreachable', detail_key: '', partial_text: '' })
    x.end(c, 'network_unreachable', '')
    await sent
    expect(x.th.messages[1].chat?.proxyIgnored).toBeFalsy()
  })
})

describe('chatOf', () => {
  const reply = (id: string, body: string, extra: object, status: 'complete' | 'interrupted' = 'complete') =>
    stored(id, 'tutor', body, { mode: 'explain', model_label: 'L · m', visuals: [], context_summary: null, ...extra }, status)

  it('reads the replies of the free chat, the offline script and older versions', () => {
    const out = chatOf([
      stored('1', 'learner', 'q', { mode: 'explain', attachment: { kind: 'excerpt', label: 'a.pdf', text: 'x' } }),
      reply('2', '', { code: 'network_unreachable' }, 'interrupted'),
      reply('3', 'half', { code: 'cancelled' }, 'interrupted'),
      reply('4', 'all', { truncated: true }),
      stored('5', 'tutor', 'offline', { offline: { intent: 'wave', visuals: [] } }),
      stored('6', 'tutor', 'old', { tutor: { source: 'local', state: 'done', skill: 'question' } }),
      { ...stored('7', 'learner', 'x', null), kind: 'system' },
      stored('8', 'tutor', 'what', { nonsense: 1 }),
    ])
    expect(out.map((m) => m.id)).toEqual(['1', '3', '4', '5', '6'])
    expect(out[0].attachment).toEqual({ kind: 'excerpt', label: 'a.pdf', text: 'x' })
    expect(out[1].chat?.state).toBe('interrupted')
    expect(out[2].chat).toMatchObject({ state: 'done', truncated: true })
    expect(out[3].offline?.intent).toBe('wave')
  })

  it('keeps a failure without a word when it is the last message', () => {
    expect(chatOf([stored('1', 'learner', 'q', null), reply('2', '', { code: 'cli_timeout' }, 'interrupted')])[1].chat).toMatchObject({ state: 'failed', code: 'cli_timeout' })
  })

  it('reads failed visual blocks from storage and still ignores unknown future kinds', () => {
    const [m] = chatOf([
      reply('1', 'Look here and here.', {
        visuals: [
          { at: 9, block: { kind: 'failed' } },
          { at: 9, block: { kind: 'failed', wanted: 'svg' } },
          { at: 12, block: { kind: 'future_3d_widget', data: 42 } },
        ],
      }),
    ])
    expect(m.chat?.visuals).toEqual([
      { at: 9, block: { kind: 'failed' }, index: 0 },
      { at: 9, block: { kind: 'failed' }, index: 1 },
    ])
  })

  it('keeps a good drawing after four lost ones', () => {
    const svg = { kind: 'svg', title: 'Kept', svg: '<svg/>' }
    const visuals = [...Array.from({ length: 5 }, (_, at) => ({ at, block: { kind: 'failed' } })), { at: 9, block: svg }]
    const [m] = chatOf([reply('1', 'A long reply.', { visuals })])
    expect(m.chat?.visuals.map((v) => v.block.kind)).toEqual(['failed', 'failed', 'failed', 'failed', 'svg'])
  })

  it('renders failed visuals in place as quiet notes, several in a row', () => {
    const message: ChatMessage = {
      id: 'm1',
      role: 'tutor',
      text: 'Before. After.',
      chat: {
        state: 'done',
        code: null,
        label: 'L · m',
        visuals: [
          { at: 7, block: { kind: 'failed' } },
          { at: 7, block: { kind: 'failed' } },
        ],
        summary: null,
        truncated: false,
      },
    }
    const html = render(ChatReplyView, {
      props: {
        message,
        waiting: 'Thinking',
        onsave: async () => true,
        scene: (() => '') as never,
      },
    }).body
    const matches = html.match(/data-testid="visual-failed"/g) ?? []
    expect(matches).toHaveLength(2)
    expect(html).toContain('A drawing belongs here, but it could not be shown.')
  })

  it('drops visuals of an unexpected shape', () => {
    const plot = { kind: 'function_plot', title: 't', expr: 'x', x: [0, 1], y: [0, 1], points: [[0, 0], [1, null]], table: [] }
    const [m] = chatOf([
      reply('1', 'abc', {
        visuals: [
          { at: 99, block: plot },
          { at: 1, block: { ...plot, points: [[0, 'x']] } },
          { at: 1, block: { kind: 'svg', title: 't', svg: 5 } },
          { at: 0, block: { kind: 'scene_update', scene: 'unit_circle', params: [150], lens: 'nope', marks: null } },
          null,
        ],
      }),
    ])
    expect(m.chat?.visuals.map((v) => [v.at, v.block.kind])).toEqual([[0, 'scene_update'], [3, 'function_plot']])
    expect(m.chat?.visuals[0].block).not.toHaveProperty('lens')
  })
})

describe('asking for a task in plain words', () => {
  function tasked(allowed = true) {
    const x = setup()
    const ontask = vi.fn()
    const flow = new ChatFlow({ port: () => x.port, locale: () => 'en', title: () => 'Atoms', scene: () => null, tasks: () => allowed, ontask })
    return { ...x, flow, ontask }
  }

  it('flags the request and starts one task when the reply is complete', async () => {
    const x = tasked()
    const sent = x.flow.send(x.th, 'give me a task')
    expect(x.calls[0].request.task_follows).toBe(true)
    x.calls[0].emit({ kind: 'delta', seq: 1, text: 'It is below.' })
    expect(x.ontask).not.toHaveBeenCalled()
    x.end(x.calls[0], 'valid', 'It is below.')
    await sent
    expect(x.ontask).toHaveBeenCalledTimes(1)
    expect(x.ontask.mock.calls[0][2].text).toBe('give me a task')
  })

  it('leaves other messages, and places without tasks, alone', async () => {
    for (const [x, text] of [[tasked(), 'how do I solve this problem'], [tasked(false), 'give me a task']] as const) {
      const sent = x.flow.send(x.th, text)
      expect(x.calls[0].request).not.toHaveProperty('task_follows')
      x.end(x.calls[0], 'valid', 'Sure.')
      await sent
      expect(x.ontask).not.toHaveBeenCalled()
    }
  })

  it('starts nothing for a failed or stopped reply, and one task once a retry succeeds', async () => {
    const x = tasked()
    let sent = x.flow.send(x.th, 'дай задачу')
    x.end(x.calls[0], 'timeout', 'Half')
    await sent
    expect(x.ontask).not.toHaveBeenCalled()

    sent = x.flow.retry(x.th, x.th.messages[0])
    x.calls[1].emit({ kind: 'delta', seq: 1, text: 'Here' })
    x.flow.stop()
    // Complete at the same moment: the reply stays, but the learner said stop.
    x.end(x.calls[1], 'valid', 'Here')
    await sent
    expect(x.ontask).not.toHaveBeenCalled()

    sent = x.flow.retry(x.th, x.th.messages[0])
    x.end(x.calls[2], 'valid', 'Below.')
    await sent
    sent = x.flow.retry(x.th, x.th.messages[0])
    x.end(x.calls[3], 'valid', 'Below again.')
    await sent
    expect(x.ontask).toHaveBeenCalledTimes(1)
  })
})

describe('queued message while replying', () => {
  const flushMicrotasks = async () => {
    for (let i = 0; i < 4; i++) await Promise.resolve()
  }

  function queuedSetup(extra: Partial<ConstructorParameters<typeof ChatFlow>[0]> = {}) {
    const x = setup()
    const onqueued = vi.fn()
    const flow = new ChatFlow({
      port: () => x.port,
      locale: () => 'en',
      title: () => 'Atoms',
      scene: () => null,
      onsent: x.onsent,
      onended: x.onended,
      onwithdrawn: x.onwithdrawn,
      onqueued,
      ...extra,
    })
    return { ...x, flow, onqueued }
  }

  it('sends the queued message via queueMicrotask after #close() on a complete reply, keeping mode and attachment', async () => {
    const order: string[] = []
    const sendQueued = vi.fn(async (th: LessonThread, item: QueuedMessage) => {
      order.push(`send:${x.flow.phase}`)
      void x.flow.send(th, item.text, item.attachment)
      return true
    })
    const x = queuedSetup({
      onended: () => order.push(`ended:${x.flow.phase}`),
      sendQueued,
    })
    x.th.mode = 'guided'
    const sent = x.flow.send(x.th, 'First')
    const attachment = { kind: 'notes', text: 'my note' } as const
    x.th.draft = 'Second'
    x.th.attachment = attachment
    expect(enqueueDraft(x.th)).toBe(true)
    expect(x.th.draft).toBe('')
    expect(x.th.attachment).toBeNull()
    expect(x.th.queued).toEqual({ text: 'Second', attachment })

    // Even when the Guided reply ends with a question, the queued message still goes.
    x.end(x.calls[0], 'valid', 'What do you think happens next?')
    await sent
    await flushMicrotasks()

    expect(order).toEqual(['ended:idle', 'send:idle'])
    expect(sendQueued).toHaveBeenCalledTimes(1)
    expect(x.calls).toHaveLength(2)
    expect(x.calls[1].request).toMatchObject({
      mode: 'guided',
      message: 'Second',
      attachment: { kind: 'note', text: 'my note' },
    })
    expect(x.th.queued).toBeNull()
  })

  it('Stop while streaming sends nothing and puts queue before typed draft with attachment', async () => {
    const x = queuedSetup()
    const attachment = { kind: 'graph', text: 'x = 2' } as const
    const sent = x.flow.send(x.th, 'First')
    x.calls[0].emit({ kind: 'delta', seq: 1, text: 'half' })
    x.th.queued = { text: 'Queued', attachment }
    x.th.draft = 'Typed next'

    x.flow.stop()
    expect(x.th.queued).toBeNull()
    expect(x.th.draft).toBe('Queued\n\nTyped next')
    expect(x.th.attachment).toEqual(attachment)

    x.end(x.calls[0], 'cancelled', 'half')
    await sent
    await flushMicrotasks()
    expect(x.calls).toHaveLength(1)
  })

  it('Stop racing with done still sends nothing from the queue', async () => {
    const x = queuedSetup()
    const sent = x.flow.send(x.th, 'First')
    x.calls[0].emit({ kind: 'delta', seq: 1, text: 'done' })
    x.th.queued = { text: 'Queued', attachment: null }

    x.flow.stop()
    x.end(x.calls[0], 'valid', 'done')
    await sent
    await flushMicrotasks()

    expect(x.calls).toHaveLength(1)
    expect(x.th.draft).toBe('Queued')
    expect(x.th.queued).toBeNull()
  })

  it('reply error or refusal sends nothing and returns queued text + attachment to composer', async () => {
    for (const finish of [
      (x: ReturnType<typeof queuedSetup>) => x.end(x.calls[0], 'timed_out_total', 'partial'),
      (x: ReturnType<typeof queuedSetup>) => x.calls[0].finish({ route: 'unavailable', code: 'missing_key' }),
      (x: ReturnType<typeof queuedSetup>) => x.calls[0].fail({ code: 'internal', message: 'boom', retryable: true }),
    ]) {
      const x = queuedSetup()
      const attachment = { kind: 'excerpt', label: 'a.txt', text: 'snippet' } as const
      const sent = x.flow.send(x.th, 'First')
      x.th.queued = { text: 'Queued', attachment }
      x.th.draft = 'Typed'

      finish(x)
      await sent
      await flushMicrotasks()

      expect(x.calls).toHaveLength(1)
      expect(x.th.queued).toBeNull()
      expect(x.th.draft).toBe('Queued\n\nTyped')
      expect(x.th.attachment).toEqual(attachment)
    }
  })

  it('returns queued text and attachment to composer when the normal send path refuses', async () => {
    const sendQueued = vi.fn(async () => false)
    const x = queuedSetup({ sendQueued })
    const attachment = { kind: 'notes', text: 'note' } as const
    const sent = x.flow.send(x.th, 'First')
    x.th.queued = { text: 'Queued', attachment }
    x.th.draft = 'More'

    x.end(x.calls[0], 'valid', 'Done.')
    await sent
    await flushMicrotasks()

    expect(sendQueued).toHaveBeenCalledTimes(1)
    expect(x.calls).toHaveLength(1)
    expect(x.th.queued).toBeNull()
    expect(x.th.draft).toBe('Queued\n\nMore')
    expect(x.th.attachment).toEqual(attachment)
    expect(x.onqueued).toHaveBeenCalled()
  })

  it('task_follows runs ontask first, then behaves as normal send (sends if allowed, restores if refused)', async () => {
    const order: string[] = []
    const allowed = queuedSetup({
      tasks: () => true,
      ontask: () => order.push('task'),
      sendQueued: async (th, item) => {
        order.push('send')
        void allowed.flow.send(th, item.text, item.attachment)
        return true
      },
    })
    const s1 = allowed.flow.send(allowed.th, 'give me a task')
    expect(allowed.calls[0].request.task_follows).toBe(true)
    allowed.th.queued = { text: 'And explain why', attachment: null }
    allowed.end(allowed.calls[0], 'valid', 'Task below.')
    await s1
    await flushMicrotasks()
    expect(order).toEqual(['task', 'send'])
    expect(allowed.calls).toHaveLength(2)

    let taskOpened = false
    const refused = queuedSetup({
      tasks: () => true,
      ontask: () => {
        taskOpened = true
      },
      sendQueued: async () => !taskOpened,
    })
    const attachment = { kind: 'notes', text: 'ref' } as const
    const s2 = refused.flow.send(refused.th, 'give me a task')
    refused.th.queued = { text: 'Wait', attachment }
    refused.th.draft = 'extra'
    refused.end(refused.calls[0], 'valid', 'Task below.')
    await s2
    await flushMicrotasks()
    expect(taskOpened).toBe(true)
    expect(refused.calls).toHaveLength(1)
    expect(refused.th.queued).toBeNull()
    expect(refused.th.draft).toBe('Wait\n\nextra')
    expect(refused.th.attachment).toEqual(attachment)
  })

  it('sends nothing if the topic was deleted before or just after reply completion', async () => {
    let deleted = false
    const sendQueued = vi.fn(async () => true)
    const x = queuedSetup({ gone: () => deleted, sendQueued })
    const sent = x.flow.send(x.th, 'First')
    x.th.queued = { text: 'Should not go', attachment: null }
    deleted = true

    x.end(x.calls[0], 'valid', 'Answer')
    await sent
    await flushMicrotasks()

    expect(sendQueued).not.toHaveBeenCalled()
    expect(x.calls).toHaveLength(1)
    expect(x.th.queued).toBeNull()
  })

  it('sends exactly once when the end event arrives twice', async () => {
    const sendQueued = vi.fn(async (th: LessonThread, item: QueuedMessage) => {
      void x.flow.send(th, item.text, item.attachment)
      return true
    })
    const x = queuedSetup({ sendQueued })
    const sent = x.flow.send(x.th, 'First')
    x.th.queued = { text: 'Once only', attachment: null }

    const c = x.calls[0]
    c.emit({ kind: 'delta', seq: 1, text: 'Answer' })
    c.emit(done(2, 'Answer'))
    c.emit(done(3, 'Answer'))
    c.emit({ kind: 'error', seq: 4, code: 'internal', detail_key: '', partial_text: 'Answer' })
    x.end(c, 'valid', 'Answer')
    await sent
    await flushMicrotasks()

    expect(sendQueued).toHaveBeenCalledTimes(1)
    expect(x.calls).toHaveLength(2)
    expect(x.calls[1].request.message).toBe('Once only')
  })
})

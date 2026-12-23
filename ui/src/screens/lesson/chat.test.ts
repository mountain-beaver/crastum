// The chat's state: streaming, consent, Stop against the end of a reply, refusals and Retry.
import { describe, expect, it, vi } from 'vitest'
import type { ChatEvent, ChatReply, ChatRequest, VisualBlock } from '../../lib/bridge/chat'
import type { Preview, TutorPort } from '../../lib/bridge/tutor'
import type { Message } from '../../lib/bridge/wire'
import { ChatFlow, clip, historyBefore, printable } from './chat.svelte'
import { LessonThread, chatOf, type ChatMessage } from './state.svelte'

type Emit = (e: ChatEvent) => void
interface Call {
  request: ChatRequest
  emit: Emit
  finish: (r: ChatReply) => void
  fail: (e: unknown) => void
}

const summary = { provider: 'ollama', provider_label: 'Local', model: 'm', mode: 'explain', history_turns: 0, sent_chars: 1, attachment: null, scene: false, input_tokens: 3, output_tokens: 5, cost: { kind: 'local' } } as never
const done = (seq: number, text: string): ChatEvent => ({ kind: 'done', seq, text, visuals: [], truncated: false, provider_label: 'Local', model: 'm', meter: {} as never, context_summary: summary })
const preview = (id: string) => ({ request_id: id, digest: 'd1' }) as unknown as Preview

function stored(id: string, kind: 'learner' | 'tutor', body: string, attachment: unknown, status: 'complete' | 'interrupted' = 'complete'): Message {
  return { id, thread_id: 't', ordinal: 1, kind, body, attachment, status, attempt_id: null, created_utc: 1 }
}

function setup() {
  const calls: Call[] = []
  const approved: Call[] = []
  const cancelled: string[] = []
  const open = (list: Call[], request: ChatRequest, emit: Emit) =>
    new Promise<ChatReply>((finish, fail) => list.push({ request, emit, finish, fail }))
  const port = {
    chatSend: (r: ChatRequest, e: Emit) => open(calls, r, e),
    chatApproveAndSend: (r: { request_id: string }, e: Emit) => open(approved, r as ChatRequest, e),
    chatCancel: async (r: { request_id: string }) => void cancelled.push(r.request_id),
  } as unknown as TutorPort
  const onsent = vi.fn()
  const onended = vi.fn()
  const onvisual = vi.fn()
  const onwithdrawn = vi.fn()
  const flow = new ChatFlow({ port: () => port, locale: () => 'en', title: () => 'Atoms', scene: () => null, onsent, onended, onvisual, onwithdrawn })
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
  return { calls, approved, cancelled, flow, th, onsent, onended, onvisual, onwithdrawn, end }
}

describe('ChatFlow', () => {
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

  it('Stop before the consent sheet declines it', async () => {
    const x = setup()
    const sent = x.flow.send(x.th, 'q')
    x.flow.stop()
    x.calls[0].finish({ route: 'needs_consent', preview: preview('p'), network: {} as never })
    await sent
    expect(x.flow.phase).toBe('idle')
    expect(x.flow.preview).toBeNull()
    expect(x.cancelled).toHaveLength(2)
    expect(x.th.messages).toHaveLength(0)
  })

  it('consent: approve runs the previewed digest and streams into the same reply', async () => {
    const x = setup()
    const sent = x.flow.send(x.th, 'q')
    const id = x.calls[0].request.request_id
    x.calls[0].finish({ route: 'needs_consent', preview: preview(id), network: {} as never })
    await sent
    expect(x.flow.phase).toBe('consent')
    expect(x.onsent).not.toHaveBeenCalled()
    const ran = x.flow.approve()
    expect(x.approved[0].request).toEqual({ request_id: id, digest: 'd1' })
    expect(x.flow.preview).toBeNull()
    x.approved[0].emit({ kind: 'delta', seq: 1, text: 'yes' })
    x.approved[0].finish({ route: 'finished', code: 'valid', stored: false, messages: [] })
    await ran
    expect(x.th.messages.map((m) => m.text)).toEqual(['q', 'yes'])
    expect(x.th.messages[1].chat?.state).toBe('done')
  })

  it('Stop before or during consent hands the unsent message back with its attachment', async () => {
    for (const early of [true, false]) {
      const x = setup()
      const attachment = { kind: 'notes', text: 'my note' } as const
      const sent = x.flow.send(x.th, 'Why?', attachment)
      if (early) x.flow.stop()
      x.calls[0].finish({ route: 'needs_consent', preview: preview('p'), network: {} as never })
      await sent
      if (!early) x.flow.stop()
      expect(x.flow.phase).toBe('idle')
      expect(x.th.messages).toEqual([])
      expect(x.cancelled.length).toBeGreaterThan(0)
      expect(x.onwithdrawn).toHaveBeenCalledTimes(1)
      expect(x.onwithdrawn.mock.calls[0][1]).toMatchObject({ text: 'Why?', attachment })
    }
  })

  it('leaves out control characters the host refuses', () => {
    expect(printable('a\f\u001b[31mb\u0085\n\tc\r\u007f é')).toBe('a[31mb\n\tc\r é')
    const x = setup()
    void x.flow.send(x.th, 'Page\fone', { kind: 'excerpt', text: 'x\fy', label: 'a.txt' })
    expect(x.calls[0].request).toMatchObject({ message: 'Pageone', attachment: { kind: 'excerpt', text: 'xy', label: 'a.txt' } })
  })

  it('consent: decline sends nothing and gives the message back', async () => {
    const x = setup()
    const sent = x.flow.send(x.th, 'q', { kind: 'notes', text: 'n' })
    x.calls[0].finish({ route: 'needs_consent', preview: preview('p'), network: {} as never })
    await sent
    expect(x.flow.decline()).toMatchObject({ text: 'q', attachment: { kind: 'notes', text: 'n' } })
    expect(x.th.messages).toHaveLength(0)
    expect(x.cancelled).toEqual([x.calls[0].request.request_id])
    expect(x.flow.phase).toBe('idle')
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

  it('history: words before the question, nothing unsent, at most 16 turns', () => {
    const many: ChatMessage[] = Array.from({ length: 20 }, (_, i) => ({ id: `m${i}`, role: i % 2 ? 'tutor' : 'learner', text: `t${i}` }))
    many[18].unsent = true
    many[19].text = ' '
    const q: ChatMessage = { id: 'q', role: 'learner', text: 'now' }
    const h = historyBefore([...many, q, { id: 'z', role: 'tutor', text: 'after' }], q)
    expect(h).toHaveLength(16)
    expect(h.at(-1)?.text).toBe('t17')
  })

  it('clip counts characters and keeps pairs whole', () => {
    expect(clip('😀😀😀', 2)).toBe('😀😀')
    expect(clip('ab', 2)).toBe('ab')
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

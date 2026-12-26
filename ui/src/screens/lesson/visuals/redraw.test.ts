import { describe, expect, it, vi } from 'vitest'
import type { ChatRedrawReply, ChatRedrawRequest, Redraw } from '../../../lib/bridge/chat'
import type { TutorPort } from '../../../lib/bridge/tutor'
import type { Message } from '../../../lib/bridge/wire'
import { LessonThread } from '../state.svelte'
import { RedrawFlow } from './redraw.svelte'

function deferred<T>() {
  let resolve!: (v: T) => void
  let reject!: (e: unknown) => void
  const promise = new Promise<T>((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

const OLD_SVG = { kind: 'svg' as const, title: 'Old', svg: '<svg viewBox="0 0 10 10"><rect width="4" height="4"/></svg>' }
const NEW_SVG = { kind: 'svg' as const, title: 'New', svg: '<svg viewBox="0 0 20 20"><circle cx="10" cy="10" r="5"/></svg>' }

function storedReply(id: string, redraws?: Record<string, Redraw>): Message {
  return {
    id,
    thread_id: 't1',
    kind: 'tutor',
    body: 'See the diagram.',
    status: 'complete',
    created_utc: 1,
    ordinal: 2,
    attempt_id: null,
    attachment: {
      mode: 'explain',
      model_label: 'Claude · sonnet',
      visuals: [{ at: 16, block: OLD_SVG }],
      ...(redraws ? { redraws } : {}),
      context_summary: null,
    },
  }
}

function makeThread(): LessonThread {
  const th = new LessonThread('t1', null)
  th.messages = [
    { id: 'q1', role: 'learner', text: 'Draw it' },
    {
      id: 'a1',
      role: 'tutor',
      text: 'See the diagram.',
      chat: {
        state: 'done',
        code: null,
        label: 'Claude · sonnet',
        visuals: [{ at: 16, block: OLD_SVG, index: 0 }],
        summary: null,
        truncated: false,
      },
    },
  ]
  return th
}

describe('RedrawFlow', () => {
  it('sends a w-prefixed request, ignores a second press while busy, and updates only the target message on ready', async () => {
    const reqs: ChatRedrawRequest[] = []
    const gate = deferred<ChatRedrawReply>()
    const port = {
      chatRedraw: vi.fn((r: ChatRedrawRequest) => {
        reqs.push(r)
        return gate.promise
      }),
      chatCancel: vi.fn(async () => undefined),
    } as unknown as TutorPort

    const th = makeThread()
    const flow = new RedrawFlow({ port: () => port })

    const p1 = flow.start(th, 'a1', 0, 'hard_to_read')
    expect(flow.stateOf('a1', 0)).toBe('busy')
    // Second press while busy does nothing.
    const p2 = flow.start(th, 'a1', 0, 'wrong')
    expect(reqs).toHaveLength(1)
    expect(reqs[0].request_id).toMatch(/^w-/)
    expect(reqs[0]).toEqual({ request_id: reqs[0].request_id, thread_id: 't1', message_id: 'a1', index: 0, reason: 'hard_to_read' })

    gate.resolve({ status: 'ready', message: storedReply('a1', { '0': { block: NEW_SVG, reason: 'hard_to_read' } }) })
    await Promise.all([p1, p2])

    expect(flow.stateOf('a1', 0)).toBe('idle')
    expect(th.messages[0]).toEqual({ id: 'q1', role: 'learner', text: 'Draw it' })
    expect(th.messages[1].chat?.visuals[0].redraw).toEqual({ block: NEW_SVG, reason: 'hard_to_read' })
  })

  it('keeps the old drawing and enters failed state on failure, and shows nothing when cancelled', async () => {
    const gate = deferred<ChatRedrawReply>()
    const cancel = vi.fn(async () => undefined)
    const port = {
      chatRedraw: vi.fn(() => gate.promise),
      chatCancel: cancel,
    } as unknown as TutorPort

    const th = makeThread()
    const flow = new RedrawFlow({ port: () => port })

    const p = flow.start(th, 'a1', 0, 'wrong')
    flow.stop('a1', 0)
    expect(cancel).toHaveBeenCalledTimes(1)
    gate.resolve({ status: 'failed', code: 'cancelled' })
    await p
    expect(flow.stateOf('a1', 0)).toBe('idle')
    expect(th.messages[1].chat?.visuals[0].block).toEqual(OLD_SVG)
    expect(th.messages[1].chat?.visuals[0].redraw).toBeUndefined()

    // Now a real failure:
    ;(port.chatRedraw as ReturnType<typeof vi.fn>).mockResolvedValueOnce({ status: 'failed', code: 'network' })
    await flow.start(th, 'a1', 0, 'mistake')
    expect(flow.stateOf('a1', 0)).toBe('failed')
    expect(th.messages[1].chat?.visuals[0].block).toEqual(OLD_SVG)
  })

  it('survives the reply being deleted during a redraw', async () => {
    const gate = deferred<ChatRedrawReply>()
    const port = {
      chatRedraw: vi.fn(() => gate.promise),
      chatCancel: vi.fn(async () => undefined),
    } as unknown as TutorPort

    const th = makeThread()
    const flow = new RedrawFlow({ port: () => port })
    const p = flow.start(th, 'a1', 0, 'wrong')
    th.messages = [th.messages[0]] // reply deleted
    gate.resolve({ status: 'ready', message: storedReply('a1', { '0': { block: NEW_SVG, reason: 'wrong' } }) })
    await p
    expect(flow.stateOf('a1', 0)).toBe('idle')
    expect(th.messages).toHaveLength(1)
  })

  it('toggles earlier/newer per redraw object and resets when a new redraw arrives', async () => {
    const r1: Redraw = { block: NEW_SVG, reason: 'wrong' }
    const port = {
      chatRedraw: vi.fn(async () => ({ status: 'ready' as const, message: storedReply('a1', { '0': { block: NEW_SVG, reason: 'mistake' } }) })),
      chatCancel: vi.fn(async () => undefined),
    } as unknown as TutorPort

    const th = makeThread()
    const flow = new RedrawFlow({ port: () => port })
    expect(flow.showingEarlier('a1', 0, r1)).toBe(false)
    flow.toggle('a1', 0, r1)
    expect(flow.showingEarlier('a1', 0, r1)).toBe(true)

    await flow.start(th, 'a1', 0, 'mistake')
    const latest = th.messages[1].chat!.visuals[0].redraw!
    expect(flow.showingEarlier('a1', 0, latest)).toBe(false)
  })
})

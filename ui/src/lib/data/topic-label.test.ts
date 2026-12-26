import { describe, expect, it } from 'vitest'
import type { ChatReply, ChatRequest } from '../bridge/chat'
import type { PlacesPort, TopicLabelReply } from '../bridge/places'
import type { TutorPort } from '../bridge/tutor'
import type { ThreadSummary } from '../bridge/wire'
import { topicLabeller, wantsLabel, withReplyHook } from './topic-label'

const question = 'Why is the sky blue?'
const thread = (patch: Partial<ThreadSummary> = {}): ThreadSummary => ({
  id: 'u-1', subject: 'mine', title: question, kind: 'own', topic: null, created_utc: 1, updated_utc: 1,
  archived: false, pinned: false, chat_mode: 'explain', ...patch,
})
const request = (patch: Partial<ChatRequest> = {}): ChatRequest => ({
  request_id: 'c-1', thread_id: 'u-1', topic_title: question, mode: 'explain', ui_locale: 'en', message: question, ...patch,
})

function setup(reply: () => Promise<TopicLabelReply>, th = thread()) {
  const calls: unknown[] = []
  const refreshed: string[] = []
  const asked = new Set<string>()
  const label = topicLabeller({
    thread: () => th,
    places: () => ({ topicLabel: (r: unknown) => (calls.push(r), reply()) }) as unknown as PlacesPort,
    refresh: async (id) => void refreshed.push(id),
    locale: () => 'ru',
    asked,
  })
  return { label, calls, refreshed }
}

describe('topic label', () => {
  it('asks once, after the first complete reply, and reads the new title', async () => {
    const { label, calls, refreshed } = setup(async () => ({ status: 'ready', title: 'Sky', subject: 'physics' }))
    await label(request())
    await label(request())
    expect(calls).toMatchObject([{ thread_id: 'u-1', ui_locale: 'ru' }])
    expect(refreshed).toEqual(['u-1'])
  })

  it('leaves built-in, renamed and already answered topics alone', () => {
    expect(wantsLabel(thread(), request())).toBe(true)
    expect(wantsLabel(thread({ kind: 'lesson', topic: 'slope' }), request())).toBe(false)
    expect(wantsLabel(thread({ title: 'My own name' }), request())).toBe(false)
    expect(wantsLabel(thread(), request({ history: [{ role: 'learner', text: question }, { role: 'tutor', text: 'Because.' }], message: 'And?' }))).toBe(false)
    // The first reply failed: the next complete one counts, the title is still the first question's.
    expect(wantsLabel(thread(), request({ history: [{ role: 'learner', text: question }], message: 'Again' }))).toBe(true)
  })

  it('says nothing when the model skips or the call fails', async () => {
    for (const reply of [async () => ({ status: 'skipped' }) as const, () => Promise.reject(new Error('offline'))]) {
      const { label, refreshed } = setup(reply)
      await expect(label(request())).resolves.toBeUndefined()
      expect(refreshed).toEqual([])
    }
  })

  it('hears only whole replies', async () => {
    const seen: string[] = []
    let next: ChatReply = { route: 'finished', code: 'valid', messages: [], stored: true }
    const port = withReplyHook({ chatSend: async () => next } as unknown as TutorPort, (r) => seen.push(r.request_id))
    await port.chatSend(request(), () => undefined)
    next = { route: 'finished', code: 'cancelled', messages: [], stored: true }
    await port.chatSend(request({ request_id: 'c-2' }), () => undefined)
    next = { route: 'unavailable', code: 'needs_model' }
    await port.chatSend(request({ request_id: 'c-3' }), () => undefined)
    expect(seen).toEqual(['c-1'])
  })
})

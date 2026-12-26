import { beforeEach, describe, expect, it, vi } from 'vitest'
import { data } from '../data/app.svelte'
import { freshData } from '../data/core.fixture'
import { pendingInitialPrompt } from '../data/initial-prompt.svelte'
import { newTopics } from '../data/new-topics'
import { content } from './content'
import type { WebPort } from './webstore'

const later = () => new Promise((done) => setTimeout(done, 20))

describe('a question on screen before its topic is stored', () => {
  let port: WebPort
  beforeEach(async () => {
    ;({ port } = await freshData())
  })
  const start = (text: string) => content.startTopicNow({ text, mode: 'explain' })!

  it('is there at once and stored right after', async () => {
    const { id, saved } = start('Why is the sky blue?')
    expect(content.thread(id)).toBeDefined()
    expect(pendingInitialPrompt.of(id)?.text).toBe('Why is the sky blue?')
    expect(await saved).toBe(true)
    expect((await port.threadOpen({ thread_id: id })).state?.view).toMatchObject({ initial_prompt: { text: 'Why is the sky blue?' } })
  })

  it('leaves nothing behind when the store refuses', async () => {
    vi.spyOn(port, 'threadCreate').mockRejectedValueOnce({ code: 'internal', message: 'disk full', retryable: true })
    const written = vi.spyOn(port, 'threadStateSave')
    const { id, saved } = start('Will this survive?')
    const draft = data.saveThreadState(id, { draft: 'typed early' })
    expect(await saved).toBe(false)
    await draft
    expect([data.threadSummary(id), pendingInitialPrompt.of(id), written.mock.calls.length]).toEqual([undefined, undefined, 0])
    expect(await newTopics.stored(id)).toBe(false)
  })

  it('holds every write of the topic until it is stored', async () => {
    const order: string[] = []
    const create = port.threadCreate.bind(port)
    const save = port.threadStateSave.bind(port)
    const pin = port.threadPin.bind(port)
    vi.spyOn(port, 'threadCreate').mockImplementation(async (r) => { await later(); order.push('create'); return create(r) })
    vi.spyOn(port, 'threadStateSave').mockImplementation(async (r) => { order.push('write'); return save(r) })
    vi.spyOn(port, 'threadPin').mockImplementation(async (r) => { order.push('write'); return pin(r) })
    const { id, saved } = start('Order?')
    await Promise.all([data.saveThreadState(id, { draft: 'typed early' }), data.pinThread(id, true), saved])
    expect(order[0]).toBe('create')
    expect(data.threadSummary(id)?.pinned).toBe(true)
  })

  it('opens without reading the store', async () => {
    const read = vi.spyOn(port, 'threadOpen')
    const { id, saved } = start('Nothing to read')
    expect((await data.refresh(id)).messages).toEqual([])
    expect(read).not.toHaveBeenCalled()
    await saved
  })
})

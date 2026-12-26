import { describe, expect, it } from 'vitest'
import { content } from '../bridge/content'
import { data } from '../data/app.svelte'
import { freshData } from '../data/core.fixture'
import { pendingInitialPrompt } from '../data/initial-prompt.svelte'
import { deleteTopic, pinTopic, renameTopic } from '../data/topics'
import { router } from '../router/router.svelte'
import { cleanTitle, titleFrom } from './learner'

const ask = (text: string) => content.startTopic({ text, mode: 'explain' })

describe("the learner's own topics (D-61, D-105)", () => {
  it('start from a question under My topics, keep the catalogue and are stored', async () => {
    const { port, storage } = await freshData()
    expect(content.threadSubjects().map((s) => s.id)).toEqual(['math', 'physics', 'cs'])
    const a = (await ask('  Motion   pictures '))!
    expect(a).toMatchObject({ topic: null, title: 'Motion pictures', pinned: false })
    expect(a.id).toMatch(/^u-[0-9a-z]+$/)
    await new Promise((r) => setTimeout(r, 2))
    // The same words again are a new conversation, not the old one.
    const b = (await ask('motion pictures'))!
    expect(b.id).not.toBe(a.id)
    expect(content.learnerThreads().map((th) => th.id)).toEqual([b.id, a.id])
    expect(content.thread(a.id)?.topic).toBeNull()
    expect(content.threadTitle(b)).toBe('motion pictures')
    expect(content.threadSubject(b).name).toBe('My topics')
    expect(content.threadSubjects().map((s) => s.id)).toEqual(['mine', 'math', 'physics', 'cs'])
    expect(content.subjects()).toHaveLength(3)
    expect(content.threads()).toHaveLength(7)
    expect(await ask('   ')).toBeNull()
    // Stored as own threads: a restart on the same storage lists them again.
    const own = (await port.threadList()).filter((t) => t.kind === 'own').map((t) => t.title)
    expect(own.sort()).toEqual(['Motion pictures', 'motion pictures'])
    await freshData(storage)
    expect(data.threads.filter((t) => t.kind === 'own')).toHaveLength(2)
    expect(content.learnerThreads()).toHaveLength(2)
  })

  it('keep the whole question for the chat, across a restart, until it is taken', async () => {
    const { storage } = await freshData()
    const text = `какая разница между атомом и протоном?\n${'и почему '.repeat(20)}это важно`
    const th = (await content.startTopic({ text, mode: 'guided' }))!
    expect(Array.from(th.title).length).toBeLessThanOrEqual(72)
    expect(pendingInitialPrompt.of(th.id)).toEqual({ text, mode: 'guided' })
    pendingInitialPrompt.forget(th.id)
    await freshData(storage)
    await data.refresh(th.id)
    expect(pendingInitialPrompt.of(th.id)).toEqual({ text, mode: 'guided' })
    // A saved draft keeps it.
    await data.saveThreadState(th.id, { draft: 'and more' })
    expect(await pendingInitialPrompt.take(th.id)).toEqual({ text, mode: 'guided' })
    expect(pendingInitialPrompt.of(th.id)).toBeUndefined()
    await data.refresh(th.id)
    expect(pendingInitialPrompt.of(th.id)).toBeUndefined()
    expect(data.details[th.id].state?.draft).toBe('and more')
  })

  it('are not opened when the store refuses them, and a refused delete leaves them open', async () => {
    const { port } = await freshData()
    const refuse = async () => Promise.reject(new Error('disk full'))
    const { threadCreate, threadDelete } = port
    port.threadCreate = refuse
    expect(await ask('Lost?')).toBeNull()
    expect(content.learnerThreads()).toEqual([])
    port.threadCreate = threadCreate
    const th = (await ask('Kept\u0001 topic'))!
    expect(th.title).toBe('Kept topic')
    router.openThread(th.id)
    port.threadDelete = refuse
    expect(await deleteTopic(th.id)).toBe(false)
    expect([router.area, router.threadId]).toEqual(['lesson', th.id])
    expect(data.isGone(th.id)).toBe(false)
    port.threadDelete = threadDelete
    expect(await deleteTopic(th.id)).toBe(true)
    expect(data.isGone(th.id)).toBe(true)
  })

  it('can be renamed, pinned first and deleted', async () => {
    const { storage } = await freshData()
    const a = (await ask('First'))!
    await new Promise((r) => setTimeout(r, 2))
    const b = (await ask('Second'))!
    expect(await pinTopic(a.id, true)).toBe(true)
    expect(content.learnerThreads().map((th) => th.id)).toEqual([a.id, b.id])
    expect(await renameTopic(b.id, '  Renamed  topic ')).toBe(true)
    expect(await renameTopic(b.id, '   ')).toBe(false)
    router.openThread(b.id)
    expect(await deleteTopic(b.id)).toBe(true)
    expect(router.area).toBe('start')
    expect(content.thread(b.id)).toBeUndefined()
    expect(content.thread(router.threadId)).toBeDefined()
    await freshData(storage)
    expect(content.learnerThreads().map((th) => [th.title, th.pinned])).toEqual([['First', true]])
  })

  it('cut titles by characters, not UTF-16 units, with no space left at the end', () => {
    expect(cleanTitle('x'.repeat(300))).toHaveLength(120)
    expect(cleanTitle(`${'a'.repeat(119)} b`)).toBe('a'.repeat(119))
    expect(Array.from(cleanTitle('😀'.repeat(130)))).toHaveLength(120)
  })
  it('make a short title from a long question, cut between words', () => {
    expect(titleFrom(' why  is the sky blue? ')).toBe('why is the sky blue?')
    const long = titleFrom('explain how TCP congestion control works, and why it needs slow start at all in practice')
    expect(long).toBe('explain how TCP congestion control works, and why it needs slow start…')
    expect(Array.from(titleFrom('😀'.repeat(130)))).toHaveLength(72)
    expect(titleFrom('x'.repeat(72))).toBe('x'.repeat(72))
  })
})

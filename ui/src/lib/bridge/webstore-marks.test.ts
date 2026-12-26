// Tasks taken out of the review, "I don't know" and what a topic keeps on this device, in the web
// demo with the real core.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { localDayStart } from '../format'
import { core } from '../data/core.fixture'
import { ASIDE_KEY } from './webstore-aside'
import { STORE_KEY, createWebPort, type KeyValue, type WebPort } from './webstore'

class Memory implements KeyValue {
  map = new Map<string, string>()
  getItem = (k: string) => this.map.get(k) ?? null
  setItem = (k: string, v: string) => void this.map.set(k, v)
  removeItem = (k: string) => void this.map.delete(k)
}

const DAY = 86_400_000
let file = ''
const open = (storage: KeyValue | null = new Memory()) => createWebPort({ core: core(), storage, download: (_n, text) => void (file = text) })
const code = (p: Promise<unknown>) => p.then(() => 'ok', (e: { code: string }) => e.code)
const queue = async (p: WebPort) => (await p.reviewQueue({ day_start_utc: localDayStart(new Date()) })).items

beforeEach(() => {
  vi.useFakeTimers({ now: Date.UTC(2026, 11, 1, 12), toFake: ['Date'] })
})
afterEach(() => vi.useRealTimers())

/** A learner with one due task: a lesson task solved weeks ago. */
async function withDue(storage: KeyValue = new Memory()) {
  const port = open(storage)
  await port.threadCreate({ id: 't-1', subject: 'math', title: 'Sine', kind: 'lesson', topic: 'sine' })
  await port.sessionBegin({ thread_id: 't-1', session_id: 's-1', pack_id: 'atlas.sine', pack_rev: 1, task_id: 'sine-30', mode: 'guided' })
  await port.attemptSubmit({ session_id: 's-1', client_event: 'e-1', answer: { kind: 'numeric', value: 0.5 } })
  vi.setSystemTime(Date.now() + 30 * DAY)
  const [item] = await queue(port)
  expect(item).toBeDefined()
  return { storage, port, item, ref: { pack_id: item.pack, task_id: item.task } }
}

describe('a task taken out of the review', () => {
  it('leaves the queue, is listed, and comes back where it stood', async () => {
    const { storage, port, item, ref } = await withDue()
    await port.places.taskWithdraw({ ...ref, reason: 'unclear' })
    expect((await queue(port)).map((i) => i.task)).not.toContain(item.task)
    const again = open(storage)
    expect(again.notices).toEqual([])
    expect(await again.places.withdrawnList()).toEqual([
      { ...ref, title: expect.any(String), prompt: expect.any(String), reason: 'unclear', withdrawn_utc: Date.now() },
    ])
    expect(await again.places.skillList({ day_start_utc: localDayStart(new Date()) })).toEqual([])
    await again.places.taskRestore(ref)
    expect(await again.places.withdrawnList()).toEqual([])
    expect((await queue(again))[0]).toEqual(item)
  })

  it('takes another reason, and refuses what is no task or no reason', async () => {
    const { port, ref } = await withDue()
    await port.places.taskWithdraw({ ...ref, reason: 'answer' })
    await port.places.taskWithdraw({ ...ref, reason: 'off_topic' })
    expect((await port.places.withdrawnList()).map((w) => w.reason)).toEqual(['off_topic'])
    expect(await code(port.places.taskWithdraw({ ...ref, task_id: 'no-such', reason: 'answer' }))).toBe('not_found')
    expect(await code(port.places.taskWithdraw({ ...ref, reason: 'boring' as never }))).toBe('invalid')
    // Nothing to put back is no error, as in the native store.
    expect(await code(port.places.taskRestore({ ...ref, task_id: 'no-such' }))).toBe('ok')
  })

  it('goes through a backup, and a merge keeps the mark that is here', async () => {
    const { port, ref } = await withDue()
    await port.places.taskWithdraw({ ...ref, reason: 'answer' })
    await port.backupExport()
    const text = file
    const restore = async (to: WebPort, mode: 'merge' | 'replace') => {
      const preview = await to.backupPreview({ text, bytes: text.length })
      await to.backupRestore({ token: preview!.token, mode })
      return (await to.places.withdrawnList()).map((w) => w.reason)
    }
    expect(await restore(open(), 'merge')).toEqual(['answer'])
    expect(await restore(open(), 'replace')).toEqual(['answer'])
    await port.places.taskRestore(ref)
    expect(await restore(port, 'merge')).toEqual([])
  })

  it('damaged marks are not taken in', async () => {
    const { storage, port, ref } = await withDue()
    await port.places.taskWithdraw({ ...ref, reason: 'answer' })
    const stored = JSON.parse(storage.getItem(STORE_KEY)!)
    const [mark] = stored.task_marks
    for (const bad of [{ ...mark, skill: 'x' }, { ...mark, reason: 'why' }, { ...mark, withdrawn: 1 }, { ...mark, more: 1 }]) {
      const other = new Memory()
      other.setItem(STORE_KEY, JSON.stringify({ ...stored, task_marks: [bad] }))
      expect(open(other).notices).toHaveLength(1)
    }
  })
})

describe('"I don\'t know" in the review', () => {
  it('shows the right answer, comes back tomorrow, survives a restart and takes no confidence', async () => {
    const { storage, port, item } = await withDue()
    const r = { pack_id: item.pack, pack_rev: item.pack_rev, task_id: item.task, kind: item.kind, variant: item.variant, client_event: 'rv-1', answer: { kind: 'unknown' as const } }
    expect(await code(port.reviewAnswer({ ...r, evidence: { confidence: 2 } }))).not.toBe('ok')
    const { receipt } = await port.reviewAnswer(r)
    expect(receipt).toMatchObject({ correct: false, feedback: { kind: 'not_known' }, misconception: null })
    expect(receipt.expected).toBeTruthy()
    expect(receipt.due_utc - Date.now()).toBeLessThan(2 * DAY)
    const again = open(storage)
    expect(again.notices).toEqual([])
    expect((await again.reviewAnswer(r)).replayed).toBe(true)
  })
})

describe('what a topic keeps beside its conversation', () => {
  it('survives a restart, stays out of the backup and goes with the topic', async () => {
    const storage = new Memory()
    const port = open(storage)
    for (const id of ['u-1', 'u-2']) {
      await port.threadCreate({ id, subject: 'mine', title: id, kind: 'own' })
      await port.places.threadAsidePut({ thread_id: id, key: 'answer', value: { text: `half of ${id}` } })
    }
    const again = open(storage)
    expect(await again.places.threadAsideGet({ thread_id: 'u-1', key: 'answer' })).toEqual({ text: 'half of u-1' })
    expect(await again.places.threadAsideGet({ thread_id: 'u-1', key: 'check' })).toBeNull()
    await again.backupExport()
    expect(file).not.toContain('half of')
    await again.threadDelete({ thread_id: 'u-1' })
    expect(storage.map.get(ASIDE_KEY)).not.toContain('u-1')
    await again.places.threadAsidePut({ thread_id: 'u-2', key: 'answer', value: null })
    expect(storage.map.get(ASIDE_KEY)).toBe('{}')
  })

  it('does not move to the topics of a backup that replaces the data', async () => {
    const port = open()
    await port.threadCreate({ id: 'u-1', subject: 'mine', title: 'One', kind: 'own' })
    await port.backupExport()
    await port.places.threadAsidePut({ thread_id: 'u-1', key: 'answer', value: 'mine' })
    for (const [mode, kept] of [['merge', 'mine'], ['replace', null]] as const) {
      const preview = await port.backupPreview({ text: file, bytes: file.length })
      await port.backupRestore({ token: preview!.token, mode })
      expect(await port.places.threadAsideGet({ thread_id: 'u-1', key: 'answer' })).toBe(kept)
    }
  })

  it('refuses another key and too much, and reads damage as nothing', async () => {
    const storage = new Memory()
    const port = open(storage)
    await port.threadCreate({ id: 'u-1', subject: 'mine', title: 'One', kind: 'own' })
    expect(await code(port.places.threadAsidePut({ thread_id: 'u-1', key: 'other' as never, value: 1 }))).toBe('invalid')
    expect(await code(port.places.threadAsidePut({ thread_id: 'u-1', key: 'check', value: 'x'.repeat(300_000) }))).toBe('invalid')
    for (const bad of ['{', '[]', '{"u-1":3}']) {
      storage.setItem(ASIDE_KEY, bad)
      expect(await port.places.threadAsideGet({ thread_id: 'u-1', key: 'check' })).toBeNull()
    }
    const tab = open(null)
    await tab.threadCreate({ id: 'u-1', subject: 'mine', title: 'One', kind: 'own' })
    await tab.places.threadAsidePut({ thread_id: 'u-1', key: 'check', value: [1] })
    expect(await tab.places.threadAsideGet({ thread_id: 'u-1', key: 'check' })).toEqual([1])
  })
})

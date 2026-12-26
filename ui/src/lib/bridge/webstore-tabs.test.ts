// The browser copy of the data with two tabs open and with stored data that does not read:
// nothing the learner saved is written over.
import { readFileSync } from 'node:fs'
import { beforeAll, describe, expect, it } from 'vitest'
import * as wasm from '../wasm/pkg/atlas_web.js'
import { STORE_KEY, createWebPort, type CoreBindings, type KeyValue, type WebPort } from './webstore'

beforeAll(() => {
  wasm.initSync({ module: readFileSync(new URL('../wasm/pkg/atlas_web_bg.wasm', import.meta.url)) })
})

/** localStorage of Chromium: 5 Mi characters for keys and values together. */
class Quota implements KeyValue {
  map = new Map<string, string>()
  constructor(readonly max = 5 * 1024 * 1024) {}
  getItem(k: string) {
    return this.map.get(k) ?? null
  }
  removeItem(k: string) {
    this.map.delete(k)
  }
  setItem(k: string, v: string) {
    let n = k.length + v.length
    for (const [a, b] of this.map) if (a !== k) n += a.length + b.length
    if (n > this.max) throw new DOMException('no room', 'QuotaExceededError')
    this.map.set(k, v)
  }
  has(text: string) {
    return [...this.map.values()].includes(text)
  }
}

let clock = 1_797_411_600_000
const core = wasm as unknown as CoreBindings
let saved = ''
const open = (storage: KeyValue) =>
  createWebPort({ core: core as never, storage, now: () => (clock += 1000), token: () => 'tok', download: (_name, text) => (saved = text) })
const save = (p: WebPort, id: string, body = id) => p.noteSave({ id, topic: null, thread_id: null, body } as never)
const notes = async (p: WebPort) => (await p.noteList()).map((n) => n.id).sort()
const codeOf = (p: Promise<unknown>) =>
  p.then(
    () => 'ok',
    (e: { code: string }) => e.code,
  )
/** Stored data that this build cannot read. */
const spoil = (s: Quota) => s.map.set(STORE_KEY, s.map.get(STORE_KEY) + 'x')

describe('two tabs', () => {
  it('keep what the other one saved, whoever saves last', async () => {
    const s = new Quota()
    const [a, b] = [open(s), open(s)]
    await save(a, 'n-a')
    await save(b, 'n-b')
    await save(a, 'n-c')
    expect(await notes(a)).toEqual(['n-a', 'n-b', 'n-c'])
    expect(await notes(open(s))).toEqual(['n-a', 'n-b', 'n-c'])
  })

  it('a restore previewed before the other tab saved is previewed again', async () => {
    const s = new Quota()
    const a = open(s)
    await save(a, 'n-a')
    const b = open(s)
    await save(b, 'n-b')
    await a.backupExport()
    expect(Object.keys(JSON.parse(saved).data.notes)).toHaveLength(2)
    const p = await a.backupPreview({ text: saved, bytes: saved.length })
    await save(b, 'n-c')
    expect(await codeOf(a.backupRestore({ token: p!.token, mode: 'replace' }))).toBe('conflict')
    expect(await notes(open(s))).toEqual(['n-a', 'n-b', 'n-c'])
  })

  it('a page that cannot read what the other one saved changes nothing', async () => {
    const s = new Quota()
    const a = open(s)
    await save(a, 'n-a')
    spoil(s)
    const theirs = s.map.get(STORE_KEY)
    expect(await codeOf(save(a, 'n-late'))).toBe('conflict')
    expect([...s.map]).toEqual([[STORE_KEY, theirs]])
    const newer = '{"format":"atlas-web-store","version":99}'
    s.map.set(STORE_KEY, newer)
    expect(await codeOf(save(a, 'n-late'))).toBe('unsupported_version')
    expect([...s.map]).toEqual([[STORE_KEY, newer]])
  })

  it('data cleared in the other tab stays cleared', async () => {
    const s = new Quota()
    const a = open(s)
    await save(a, 'n-a')
    s.map.clear()
    await save(a, 'n-b')
    expect(await notes(open(s))).toEqual(['n-b'])
  })
})

describe('stored data that does not read', () => {
  it('above half of the quota is moved aside, not written over', async () => {
    const s = new Quota(200_000)
    const p = open(s)
    for (let i = 0; i < 4; i++) await save(p, `n-${i}`, 'x'.repeat(30_000))
    spoil(s)
    const before = s.map.get(STORE_KEY)!
    expect(before.length).toBeGreaterThan(s.max / 2)
    const q = open(s)
    expect(q.notices).toEqual(['corrupt'])
    await save(q, 'n-new')
    expect(s.has(before)).toBe(true)
    expect(await notes(open(s))).toEqual(['n-new'])
  })

  it('without room for its new name it stays where it is and nothing is saved', async () => {
    const s = new Quota(100_000)
    const text = 'x'.repeat(s.max - STORE_KEY.length)
    s.map.set(STORE_KEY, text)
    const q = open(s)
    expect(await codeOf(save(q, 'n-new'))).toBe('corrupt')
    expect([...s.map]).toEqual([[STORE_KEY, text]])
  })

  it('a second damage keeps the first copy', async () => {
    const s = new Quota()
    const kept: string[] = []
    for (const id of ['n-1', 'n-2', 'n-3']) {
      await save(open(s), id)
      spoil(s)
      kept.push(s.map.get(STORE_KEY)!)
      open(s)
    }
    expect(kept.every((t) => s.has(t))).toBe(true)
    expect(s.map.has(STORE_KEY)).toBe(false)
  })
})

it('a full storage refuses the write and keeps every earlier byte', async () => {
  const s = new Quota(100_000)
  const p = open(s)
  await save(p, 'n-1', 'x'.repeat(60_000))
  const before = s.map.get(STORE_KEY)
  expect(await codeOf(save(p, 'n-2', 'x'.repeat(60_000)))).toBe('storage_full')
  expect(s.map.get(STORE_KEY)).toBe(before)
  await save(p, 'n-3')
  expect(await notes(open(s))).toEqual(['n-1', 'n-3'])
})

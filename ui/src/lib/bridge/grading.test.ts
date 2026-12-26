// Grading by the first submission in the web store (docs/proposals/atlas-tutor, package
// WP-01; decision D-75). The same traces and expectations as the native store's
// crates/store/tests/grading.rs: a wrong answer writes a miss at once and its correction
// writes nothing (D-113), and data written by the old rule is read without being rewritten.
import { readFileSync } from 'node:fs'
import { beforeAll, describe, expect, it } from 'vitest'
import * as wasm from '../wasm/pkg/atlas_web.js'
import { STORE_KEY, createWebPort, type CoreBindings, type KeyValue, type WebPort } from './webstore'

const FIXTURE = new URL('../../../tests/fixtures/webstore-v2.json', import.meta.url)
const core = wasm as unknown as CoreBindings
const T0 = 1_797_411_600_000

class MemoryStorage implements KeyValue {
  map = new Map<string, string>()
  getItem(k: string) {
    return this.map.get(k) ?? null
  }
  setItem(k: string, v: string) {
    this.map.set(k, v)
  }
  removeItem(k: string) {
    this.map.delete(k)
  }
}

function port(storage: KeyValue, start = T0): WebPort {
  let t = start
  let n = 0
  return createWebPort({ core, storage, now: () => (t += 1000), token: () => `tok-${++n}` })
}

const stored = (s: MemoryStorage) => JSON.parse(s.getItem(STORE_KEY) ?? '{}')
const card = (s: MemoryStorage, skill: string) => (stored(s).reviews as { skill: string; memory: Record<string, unknown> }[]).find((r) => r.skill === skill)?.memory
const pick = (key: string) => ({ kind: 'choice', key }) as const
const SIGN = 'atlas.sine/sign-210'

async function lesson(p: WebPort, session: string, task: string) {
  await p.sessionBegin({ thread_id: 't-sine', session_id: session, pack_id: 'atlas.sine', pack_rev: 1, task_id: task, mode: 'guided' })
}

async function signNode(p: WebPort) {
  const map = await p.knowledgeMap({ pack_id: 'atlas.sine', pack_rev: 1 })
  const node = map.nodes.find((n) => n.id === 'sign-210')
  if (!node) throw new Error('no node')
  return node
}

beforeAll(() => {
  wasm.initSync({ module: readFileSync(new URL('../wasm/pkg/atlas_web_bg.wasm', import.meta.url)) })
})

describe('grading by the first submission: web store', () => {
  it('writes the miss of a wrong pick once, however often the events are delivered', async () => {
    const s = new MemoryStorage()
    const p = port(s)
    await p.threadCreate({ id: 't-sine', subject: 'math', title: 'Sine', kind: 'lesson', topic: 'sine' })
    await lesson(p, 's-cycle', 'sign-210')
    const wrong = await p.attemptSubmit({ session_id: 's-cycle', client_event: 'c-1', answer: pick('pos') })
    expect(wrong.receipt.correct).toBe(false)
    const missed = card(s, SIGN)
    expect([missed?.last_grade, missed?.reps, missed?.lapses]).toEqual(['not_yet', 1, 1])
    expect(missed?.first_success_utc ?? null).toBeNull()
    const right = await p.attemptSubmit({ session_id: 's-cycle', client_event: 'c-2', answer: pick('neg') })
    expect(right.receipt.correct).toBe(true)
    expect(card(s, SIGN)).toEqual(missed)
    const again = await p.attemptSubmit({ session_id: 's-cycle', client_event: 'c-2', answer: pick('neg') })
    expect(again.replayed).toBe(true)
    expect(again.receipt).toEqual(right.receipt)
    const firstAgain = await p.attemptSubmit({ session_id: 's-cycle', client_event: 'c-1', answer: pick('pos') })
    expect(firstAgain.replayed).toBe(true)
    expect(firstAgain.receipt).toEqual(wrong.receipt)
    expect(card(s, SIGN)).toEqual(missed)
    // The correction is kept as learning: a solved session with both attempts.
    const view = (await p.sessionOpen({ session_id: 's-cycle' })).view
    expect(view.solved).toBe(true)
    expect(view.attempts).toBe(2)
    // The map: not credited, the correction marked.
    const node = await signNode(p)
    expect(node.category).toBe('not_yet')
    expect(node.corrected).toBe(true)
  })

  it('creates a card for a right first pick; a later wrong pick is one miss on it', async () => {
    const s = new MemoryStorage()
    const p = port(s)
    await p.threadCreate({ id: 't-sine', subject: 'math', title: 'Sine', kind: 'lesson', topic: 'sine' })
    await lesson(p, 's-first', 'sign-210')
    await p.attemptSubmit({ session_id: 's-first', client_event: 'c-1', answer: pick('neg') })
    const first = card(s, SIGN)
    expect(first?.last_grade).toBe('weak_first_try')
    expect(first?.first_success_utc ?? null).toBeNull()
    await lesson(p, 's-cycle', 'sign-210')
    await p.attemptSubmit({ session_id: 's-cycle', client_event: 'c-2', answer: pick('pos') })
    const after = card(s, SIGN)
    await p.attemptSubmit({ session_id: 's-cycle', client_event: 'c-3', answer: pick('neg') })
    expect(card(s, SIGN)).toEqual(after)
    expect(after?.last_grade).toBe('not_yet')
    expect(after?.lapses).toBe(1)
    expect(after?.first_success_utc ?? null).toBeNull()
    const node = await signNode(p)
    expect([node.category, node.weak, node.corrected]).toEqual(['first_try', true, false])
  })

  it('brings a corrected number back tomorrow and starts no clock', async () => {
    const s = new MemoryStorage()
    const p = port(s)
    await p.threadCreate({ id: 't-sine', subject: 'math', title: 'Sine', kind: 'lesson', topic: 'sine' })
    await lesson(p, 's-num', 'sine-210')
    await p.attemptSubmit({ session_id: 's-num', client_event: 'c-1', answer: { kind: 'numeric', value: 0.5 } })
    await p.attemptSubmit({ session_id: 's-num', client_event: 'c-2', answer: { kind: 'numeric', value: -0.5 } })
    const c = card(s, 'atlas.sine/sine-210')
    expect(c?.last_grade).toBe('not_yet')
    expect(c?.first_success_utc ?? null).toBeNull()
  })

  it('reads the version 2 snapshot of the old rule without rewriting cards or receipts', async () => {
    const before = JSON.parse(readFileSync(FIXTURE, 'utf8'))
    const s = new MemoryStorage()
    s.setItem(STORE_KEY, JSON.stringify(before))
    const p = port(s, T0 + 3_600_000)
    expect(s.getItem(`${STORE_KEY}.damaged`)).toBeNull()
    // The old card of the cycled options: "after retries" with a first success.
    const old = (before.reviews as { skill: string; memory: Record<string, unknown> }[]).find((r) => r.skill === SIGN)?.memory
    expect(old?.last_grade).toBe('after_retries')
    expect(typeof old?.first_success_utc).toBe('number')
    // A repeated delivery of the last event of the old session: the original receipt.
    const replay = await p.attemptSubmit({ session_id: 's-sine.sign-210.guided', client_event: 'c-2', answer: pick('neg'), evidence: { confidence: 3, reasoning: "Negative because it's on the left" } })
    expect(replay.replayed).toBe(true)
    // A write makes the adapter store what it loaded: cards, sessions and receipts as they were.
    await p.threadCreate({ id: 't-after', subject: 'math', title: 'After', kind: 'own' })
    const after = stored(s)
    expect(after.reviews).toEqual(before.reviews)
    expect(after.sessions).toEqual(before.sessions)
    expect(after.messages.filter((m: { thread_id: string }) => m.thread_id === 't-sine')).toEqual(before.messages)
    // Derived views follow today's rule.
    const node = await signNode(p)
    expect(node.category).toBe('not_yet')
    expect(node.corrected).toBe(true)
  })
})

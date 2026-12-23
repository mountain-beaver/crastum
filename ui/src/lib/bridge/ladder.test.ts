// The help ladder in the web store (docs/proposals/atlas-tutor, package WP-03a). The same
// expectations as the native store's crates/store/tests/ladder.rs: the core decides the
// level, a repeated event writes nothing, the record survives a reload, and old data with
// `worked_example` is read as a shown solution without being rewritten.
import { readFileSync } from 'node:fs'
import { beforeAll, describe, expect, it } from 'vitest'
import * as wasm from '../wasm/pkg/atlas_web.js'
import { PortError } from './port'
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

const snapshotOf = (s: MemoryStorage, session: string) => {
  const all = JSON.parse(s.getItem(STORE_KEY) ?? '{}').sessions as Record<string, { snapshot: string }> | { snapshot: string }[]
  return Object.values(all)
    .map((x) => JSON.parse(x.snapshot))
    .find((x) => x.id === session)
}

async function begin(p: WebPort, session: string, task: string, mode: 'guided' | 'solo' = 'guided') {
  await p.threadCreate({ id: 't-sine', subject: 'math', title: 'Sine', kind: 'lesson', topic: 'sine' }).catch(() => undefined)
  return p.sessionBegin({ thread_id: 't-sine', session_id: session, pack_id: 'atlas.sine', pack_rev: 1, task_id: task, mode })
}

const reasonOf = async (call: Promise<unknown>) => {
  try {
    await call
  } catch (e) {
    return e instanceof PortError ? e.code : String(e)
  }
  return 'ok'
}

beforeAll(() => {
  wasm.initSync({ module: readFileSync(new URL('../wasm/pkg/atlas_web_bg.wasm', import.meta.url)) })
})

describe('help ladder: web store', () => {
  it('gives the level the core decides and records one hint per event', async () => {
    const s = new MemoryStorage()
    const p = port(s)
    const opened = await begin(p, 's-1', 'sine-210')
    expect(opened.view.next_hint).toBe('principle')
    const first = await p.hintRequest({ session_id: 's-1', client_event: 'h-1' })
    expect([first.level, first.content.kind, first.replayed]).toEqual(['principle', 'text', false])
    // A double click and a retry after a lost reply: the same record.
    const again = await p.hintRequest({ session_id: 's-1', client_event: 'h-1' })
    expect([again.level, again.replayed]).toEqual(['principle', true])
    expect(again.content).toEqual(first.content)
    expect(snapshotOf(s, 's-1').hints).toHaveLength(1)
    // Only the solution is left: a hint request never gives it.
    expect(await reasonOf(p.hintRequest({ session_id: 's-1', client_event: 'h-2' }))).toBe('session')
    expect(snapshotOf(s, 's-1').hints).toHaveLength(1)
    const view = (await p.sessionOpen({ session_id: 's-1' })).view
    expect([view.hints_used, view.next_hint, view.solution_offered]).toEqual([1, 'worked_example', false])
  })

  it('shows the recorded help again after a reload', async () => {
    const s = new MemoryStorage()
    const first = await (async () => {
      const p = port(s)
      await begin(p, 's-1', 'sine-210')
      return p.hintRequest({ session_id: 's-1', client_event: 'h-1' })
    })()
    // A new page over the same storage.
    const p = port(s, T0 + 60_000)
    const view = (await p.sessionOpen({ session_id: 's-1' })).view
    expect(view.help.map((h) => [h.level, h.content])).toEqual([['principle', first.content]])
    expect((await p.hintRequest({ session_id: 's-1', client_event: 'h-1' })).replayed).toBe(true)
  })

  it('refuses hints in a solo session and writes nothing', async () => {
    const s = new MemoryStorage()
    const p = port(s)
    const opened = await begin(p, 's-solo', 'sine-210', 'solo')
    expect(opened.view.next_hint).toBeNull()
    expect(await reasonOf(p.hintRequest({ session_id: 's-solo', client_event: 'h-1' }))).toBe('session')
    expect(snapshotOf(s, 's-solo').hints).toEqual([])
  })

  it('reads the worked example of old data as a shown solution and does not rewrite it', async () => {
    const s = new MemoryStorage()
    const before = JSON.stringify(JSON.parse(readFileSync(FIXTURE, 'utf8')))
    s.setItem(STORE_KEY, before)
    const p = port(s)
    const view = (await p.sessionOpen({ session_id: 's-sine.sine-210.guided' })).view
    expect([view.hints_used, view.next_hint, view.solved]).toEqual([1, null, true])
    expect(view.help).toEqual([])
    expect(snapshotOf(s, 's-sine.sine-210.guided').hints[0].level).toBe('worked_example')
    expect(s.getItem(STORE_KEY)).toBe(before)
  })

  it('offers, declines and confirms the solution once, and keeps it across a reload', async () => {
    const s = new MemoryStorage()
    const p = port(s)
    await begin(p, 's-1', 'sine-210')
    // A lower level is left: the solution cannot be offered yet.
    expect(await reasonOf(p.solutionOffer({ session_id: 's-1' }))).toBe('session')
    await p.hintRequest({ session_id: 's-1', client_event: 'h-1' })
    // No confirmation without an offer.
    expect(await reasonOf(p.solutionConfirm({ session_id: 's-1', client_event: 'c-1' }))).toBe('session')
    const offered = await p.solutionOffer({ session_id: 's-1' })
    expect([offered.view.solution_offered, offered.view.help.length]).toEqual([true, 1])
    // A reload shows the offer again; declining withdraws it and records nothing.
    const again = port(s, T0 + 60_000)
    expect((await again.sessionOpen({ session_id: 's-1' })).view.solution_offered).toBe(true)
    const declined = await again.solutionDecline({ session_id: 's-1' })
    expect([declined.view.solution_offered, declined.view.help.length, declined.view.outcome]).toEqual([false, 1, null])
    await again.solutionOffer({ session_id: 's-1' })
    const shown = await again.solutionConfirm({ session_id: 's-1', client_event: 'c-1' })
    expect([shown.level, shown.replayed]).toEqual(['worked_example', false])
    expect(['answer', 'solution']).toContain(shown.content.kind)
    // The same event again: the same record, nothing new.
    const replay = await again.solutionConfirm({ session_id: 's-1', client_event: 'c-1' })
    expect([replay.replayed, replay.content]).toEqual([true, shown.content])
    const view = (await again.sessionOpen({ session_id: 's-1' })).view
    expect([view.phase, view.outcome, view.can_submit, view.solution_offered, view.next_hint]).toEqual(['done', 'solution_viewed', false, false, null])
    expect(view.help.map((h) => h.level)).toEqual(['principle', 'worked_example'])
    expect(snapshotOf(s, 's-1').hints).toHaveLength(2)
  })
})

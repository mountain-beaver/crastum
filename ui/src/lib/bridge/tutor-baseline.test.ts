// Baseline data of the tutor pedagogy work (docs/proposals/atlas-tutor, package WP-00): a
// snapshot of the web store of version 2 written by revision 1021013, before any pedagogy
// change. It holds the two traces later packages migrate: the options of sign-210 picked one
// after another (wrong with a repair, then right) and a worked example taken before any
// attempt. The tests only say that the file is what it claims to be and that today's adapter
// reads it. Regenerate on purpose only, on a revision that still writes version 2:
//   ATLAS_WRITE_TUTOR_FIXTURES=1 pnpm --dir ui exec vitest run src/lib/bridge/tutor-baseline.test.ts
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { beforeAll, describe, expect, it } from 'vitest'
import * as wasm from '../wasm/pkg/atlas_web.js'
import { STORE_KEY, STORE_VERSION, createWebPort, type CoreBindings, type KeyValue, type WebPort } from './webstore'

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

const CYCLE = 's-sine.sign-210.guided'
const SHOWN = 's-sine.sine-210.guided'

async function fill(p: WebPort) {
  await p.threadCreate({ id: 't-sine', subject: 'math', title: 'Sine', kind: 'lesson', topic: 'sine' })
  // The core draws the session seed, so a regenerated file differs in the two seed values only.
  await p.sessionBegin({ thread_id: 't-sine', session_id: CYCLE, pack_id: 'atlas.sine', pack_rev: 1, task_id: 'sign-210', mode: 'guided' })
  await p.attemptSubmit({ session_id: CYCLE, client_event: 'c-1', answer: { kind: 'choice', key: 'pos' } })
  await p.attemptSubmit({ session_id: CYCLE, client_event: 'c-2', answer: { kind: 'choice', key: 'neg' }, evidence: { confidence: 3, reasoning: "Negative because it's on the left" } })
  await p.sessionBegin({ thread_id: 't-sine', session_id: SHOWN, pack_id: 'atlas.sine', pack_rev: 1, task_id: 'sine-210', mode: 'guided' })
  // The file was written when a request could name the worked example as its level (revision 210e9f4).
  await p.hintRequest({ session_id: SHOWN, client_event: 'h-1' })
  await p.attemptSubmit({ session_id: SHOWN, client_event: 'c-3', answer: { kind: 'numeric', value: -0.5 } })
}

beforeAll(async () => {
  wasm.initSync({ module: readFileSync(new URL('../wasm/pkg/atlas_web_bg.wasm', import.meta.url)) })
  if (process.env.ATLAS_WRITE_TUTOR_FIXTURES === '1') {
    const s = new MemoryStorage()
    await fill(port(s))
    // The file holds data of the rules before WP-01, where the cycled options got review memory.
    // A revision that no longer writes it must not replace the file: use revision 210e9f4 or earlier.
    if (!(s.map.get(STORE_KEY) ?? '').includes('"skill":"atlas.sine/sign-210"')) throw new Error('this revision cannot write the baseline data; check out revision 210e9f4')
    writeFileSync(FIXTURE, `${JSON.stringify(JSON.parse(s.map.get(STORE_KEY) ?? '{}'), null, 1)}\n`)
  }
})

describe('tutor baseline: web store snapshot of version 2', () => {
  it('is a version 2 store written before the pedagogy work', () => {
    expect(existsSync(FIXTURE)).toBe(true)
    const d = JSON.parse(readFileSync(FIXTURE, 'utf8'))
    expect(d.version).toBe(2)
    // Version 3 (MVP v2) reads it: the next test loads this file through the upgrade.
    expect(STORE_VERSION).toBe(6)
  })

  it('loads in today\'s adapter without being moved aside, with both traces', async () => {
    const s = new MemoryStorage()
    s.setItem(STORE_KEY, readFileSync(FIXTURE, 'utf8'))
    const p = port(s, T0 + 3_600_000)
    expect(s.getItem(`${STORE_KEY}.damaged`)).toBeNull()
    // F-08 today: the cycled options are a finished session with two attempts and no help.
    const cycle = await p.sessionOpen({ session_id: CYCLE })
    expect(cycle.view.attempts).toBe(2)
    expect(cycle.view.hints_used).toBe(0)
    expect(cycle.view.solved).toBe(true)
    // The worked example before any attempt: one hint, then solved.
    const shown = await p.sessionOpen({ session_id: SHOWN })
    expect(shown.view.hints_used).toBe(1)
    expect(shown.view.solved).toBe(true)
    // The repair text of the wrong pick is in the stored receipt (F-03 today).
    expect(readFileSync(FIXTURE, 'utf8')).toContain('whichever side of the circle the point is on')
    // Both tasks have review memory today; R-14 changes when a card is created.
    // Read back through the adapter: a write makes it store what it loaded.
    await p.threadCreate({ id: 't-after', subject: 'math', title: 'After', kind: 'own' })
    const raw = JSON.parse(s.getItem(STORE_KEY) ?? '{}')
    const skills = JSON.stringify(raw.reviews)
    expect(skills).toContain('sign-210')
    expect(skills).toContain('sine-210')
    expect(JSON.stringify(raw.messages)).toContain('quadrant-sign')
  })
})

// Stage 04 in the web adapter, on the real atlas-web module: review memory from lesson
// sessions, the due queue and review answers, evidence with answers (D-62), calibration, the
// knowledge map, the plan graph, mixed checks, the lab through the core, version 1 data and
// backups of version 2.
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { beforeAll, describe, expect, it } from 'vitest'
import * as wasm from '../wasm/pkg/atlas_web.js'
import { PortError } from './port'
import { reviewAttemptId, sha256Hex } from './sha256'
import { STORE_KEY, createWebPort, validateData, type CoreBindings, type KeyValue, type WebPort } from './webstore'

beforeAll(() => {
  wasm.initSync({ module: readFileSync(new URL('../wasm/pkg/atlas_web_bg.wasm', import.meta.url)) })
})

const core = wasm as unknown as CoreBindings
const HOUR = 3_600_000
const DAY = 24 * HOUR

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

/** A clock that moves one second per call and jumps on request. */
function clock(start = 1_800_000_000_000) {
  let t = start
  return { now: () => (t += 1000), jump: (ms: number) => (t += ms) }
}

function port(storage: KeyValue, c = clock(), extra: { download?: (n: string, t: string) => void } = {}): WebPort {
  let n = 0
  return createWebPort({ core, storage, now: c.now, token: () => `tok-${++n}`, ...extra })
}

async function codeOf(p: Promise<unknown>): Promise<string> {
  try {
    await p
  } catch (e) {
    expect(e).toBeInstanceOf(PortError)
    return (e as PortError).code
  }
  throw new Error('expected a PortError')
}

/** The stored data, as `{ format, version, data }` (the store keeps it flat). */
function stored(s: MemoryStorage) {
  const { format, version, ...data } = JSON.parse(s.map.get(STORE_KEY) ?? '{}')
  return { format, version, data }
}

/** Solves sine-30 first try (with evidence), so its review memory exists. */
async function solvedSine(p: WebPort, evidence = { confidence: 4, reasoning: 'half of the hypotenuse' }) {
  await p.threadCreate({ id: 't-sine', subject: 'math', title: 'Sine', kind: 'lesson', topic: 'sine' })
  await p.sessionBegin({ thread_id: 't-sine', session_id: 's-sine.sine-30.guided', pack_id: 'atlas.sine', pack_rev: 1, task_id: 'sine-30', mode: 'guided' })
  return p.attemptSubmit({ session_id: 's-sine.sine-30.guided', client_event: 'e-1', answer: { kind: 'numeric', value: 0.5 }, evidence })
}

describe('sha256 and review attempt ids', () => {
  it('matches the standard vectors', () => {
    expect(sha256Hex('')).toBe('e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855')
    expect(sha256Hex('abc')).toBe('ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad')
    // Multi-byte text is hashed as UTF-8.
    for (const text of ['θ = 30°', 'x'.repeat(1000), 'review answer\nrv-1'])
      expect(sha256Hex(text)).toBe(createHash('sha256').update(text, 'utf8').digest('hex'))
    expect(reviewAttemptId('rv-1')).toBe(`a-${createHash('sha256').update('review answer\nrv-1').digest('hex').slice(0, 40)}`)
  })
})

describe('web adapter: review memory and the due queue', () => {
  it('a solved lesson task becomes due later and is answered as a review with evidence', async () => {
    const s = new MemoryStorage()
    const c = clock()
    const p = port(s, c)
    const out = await solvedSine(p)
    expect(out.receipt.solved).toBe(true)
    const data = stored(s)
    expect(data.version).toBe(6)
    expect(data.data.reviews.map((r: { skill: string }) => r.skill)).toEqual(['atlas.sine/sine-30'])
    // The evidence is kept apart from the answer, under the attempt.
    const ev = Object.entries(data.data.evidence)
    expect(ev).toHaveLength(1)
    expect(ev[0][0]).toMatch(/^attempt:/)
    expect((ev[0][1] as { confidence: number }).confidence).toBe(4)

    // Nothing is due yet; the next due time is known.
    const before = await p.reviewQueue({})
    expect(before.items).toHaveLength(0)
    expect(before.next_due_utc).toBeGreaterThan(Date.UTC(2027, 0, 1) - 10 * 365 * DAY)

    c.jump(3 * DAY)
    const q = await p.reviewQueue({})
    expect(q.items.length).toBeGreaterThan(0)
    const item = q.items[0]
    expect(item.pack).toBe('atlas.sine')
    const answer = { kind: 'numeric' as const, value: 0.5 }
    const r = await p.reviewAnswer({ pack_id: item.pack, pack_rev: item.pack_rev, task_id: item.task, kind: item.kind, variant: item.variant, client_event: 'rv-1', answer, evidence: { confidence: 5 } })
    expect(r.replayed).toBe(false)
    expect(r.receipt.correct).toBe(true)
    const after = stored(s).data
    expect(Object.keys(after.review_answers)).toEqual(['rv-1'])
    expect(after.evidence[`attempt:${reviewAttemptId('rv-1')}`].confidence).toBe(5)
    // A retry replays; the same event with other evidence is a conflict.
    const again = await p.reviewAnswer({ pack_id: item.pack, pack_rev: item.pack_rev, task_id: item.task, kind: item.kind, variant: item.variant, client_event: 'rv-1', answer, evidence: { confidence: 5 } })
    expect(again.replayed).toBe(true)
    expect(
      await codeOf(p.reviewAnswer({ pack_id: item.pack, pack_rev: item.pack_rev, task_id: item.task, kind: item.kind, variant: item.variant, client_event: 'rv-1', answer, evidence: { confidence: 2 } })),
    ).toBe('conflict')
    const done = await p.reviewQueue({})
    expect(done.answered_today).toBe(1)
    // The answer survives a restart.
    const p2 = port(s, c)
    expect((await p2.reviewQueue({})).answered_today).toBe(1)
  })

  it('a wrong review answer carries the misconception repair', async () => {
    const s = new MemoryStorage()
    const c = clock()
    const p = port(s, c)
    await solvedSine(p)
    c.jump(3 * DAY)
    const item = (await p.reviewQueue({})).items[0]
    const r = await p.reviewAnswer({ pack_id: item.pack, pack_rev: item.pack_rev, task_id: item.task, kind: item.kind, variant: item.variant, client_event: 'rv-w', answer: { kind: 'numeric', value: 0.866 } })
    expect(r.receipt.correct).toBe(false)
    expect(r.receipt.grade).toBe('not_yet')
    expect(r.receipt.misconception?.repair).toBeTruthy()
  })

  it('a lesson retry must carry the evidence it was recorded with', async () => {
    const s = new MemoryStorage()
    const p = port(s)
    await solvedSine(p)
    const same = await p.attemptSubmit({ session_id: 's-sine.sine-30.guided', client_event: 'e-1', answer: { kind: 'numeric', value: 0.5 }, evidence: { confidence: 4, reasoning: 'half of the hypotenuse' } })
    expect(same.replayed).toBe(true)
    expect(await codeOf(p.attemptSubmit({ session_id: 's-sine.sine-30.guided', client_event: 'e-1', answer: { kind: 'numeric', value: 0.5 }, evidence: { confidence: 1 } }))).toBe('conflict')
  })
})

describe('web adapter: derived views', () => {
  it('calibration counts confidence against correctness per topic', async () => {
    const s = new MemoryStorage()
    const p = port(s)
    await solvedSine(p)
    const cal = await p.calibration()
    expect(cal).toHaveLength(1)
    expect(cal[0]).toMatchObject({ topic: 'atlas.sine', answered: 1 })
    expect(cal[0].correct).toBe(1)
  })

  it('the knowledge map colours a solved task first try and lays out the rest', async () => {
    const s = new MemoryStorage()
    const p = port(s)
    await solvedSine(p)
    const map = await p.knowledgeMap({ pack_id: 'atlas.sine', pack_rev: 1 })
    expect(map.nodes.find((n) => n.id === 'sine-30')?.category).toBe('first_try')
    expect(map.nodes.filter((n) => n.category === 'unknown').length).toBeGreaterThan(0)
    expect(map.layers).toBeGreaterThan(0)
    // The lab pack maps as well.
    const lab = await p.knowledgeMap({ pack_id: 'atlas.solids', pack_rev: 1 })
    expect(lab.nodes.map((n) => n.id)).toContain('predict-cone')
  })

  it('the plan graph needs an active plan', async () => {
    const p = port(new MemoryStorage())
    expect(await codeOf(p.planGraph({}))).toBe('not_found')
  })

  it('a mixed check mixes packs, keeps exam rules and is idempotent', async () => {
    const s = new MemoryStorage()
    const p = port(s)
    await p.threadCreate({ id: 't-mixed', subject: 'math', title: 'Mixed check', kind: 'lesson', topic: 'mixed' })
    const req = {
      run_id: 'r-mixed-1',
      thread_id: 't-mixed',
      kind: 'exam' as const,
      packs: [
        { pack_id: 'atlas.sine', pack_rev: 1 },
        { pack_id: 'atlas.slope', pack_rev: 1 },
      ],
      per_pack: 2,
      seed: 7,
    }
    const st = await p.mixedCheckStart(req)
    expect(st.total).toBe(4)
    expect(st.current?.source?.pack).toMatch(/^atlas\.(sine|slope)$/)
    const again = await p.mixedCheckStart(req)
    expect(again.run_id).toBe('r-mixed-1')
    expect(await codeOf(p.mixedCheckStart({ ...req, packs: [req.packs[0], { pack_id: 'atlas.ohm', pack_rev: 1 }] }))).toBe('conflict')
    // Survives a restart as an open run.
    const open = await port(s).runsOpen()
    expect(open.map((r) => r.run_id)).toContain('r-mixed-1')
    // An answer with evidence is kept under the run item.
    const next = await p.runAnswer({ run_id: 'r-mixed-1', answer: { kind: 'numeric', value: 1 }, evidence: { confidence: 2 } }).catch(() => null)
    if (next) expect(Object.keys(stored(s).data.evidence).some((k) => k.startsWith('run:r-mixed-1:'))).toBe(true)
  })

  it('the lab prediction is a session graded by the core', async () => {
    const s = new MemoryStorage()
    const p = port(s)
    const lab = await p.labPack()
    expect(lab.id).toBe('atlas.solids')
    expect((await p.packList()).some((x) => x.id === 'atlas.solids')).toBe(false)
    await p.threadCreate({ id: 't-solids', subject: 'math', title: 'Solids lab', kind: 'lesson', topic: 'solids' })
    await p.sessionBegin({ thread_id: 't-solids', session_id: 's-solids.predict-cone.guided', pack_id: 'atlas.solids', pack_rev: 1, task_id: 'predict-cone', mode: 'guided' })
    const wrong = await p.attemptSubmit({ session_id: 's-solids.predict-cone.guided', client_event: 'l-1', answer: { kind: 'choice', key: 'half' } })
    expect(wrong.receipt.correct).toBe(false)
    const right = await p.attemptSubmit({ session_id: 's-solids.predict-cone.guided', client_event: 'l-2', answer: { kind: 'choice', key: 'third' } })
    expect(right.receipt.correct).toBe(true)
    const reading = await p.labReading({ shape: 'cone', radius_cm: 3, height_cm: 6, slice_percent: 50 })
    expect(reading.measurements.volume_in_pi_cm3).toBeCloseTo(18)
    expect(await codeOf(p.labReading({ shape: 'cone', radius_cm: 30, height_cm: 6, slice_percent: 50 }))).toBe('invalid')
    // Restarts keep the lab session.
    expect((await port(s).threadOpen({ thread_id: 't-solids' })).messages.length).toBeGreaterThan(0)
  })

  it('the curriculum view is a preference', async () => {
    const s = new MemoryStorage()
    const p = port(s)
    expect((await p.preferencesGet()).plan_view).toBe('list')
    await p.preferencesUpdate({ plan_view: 'graph' })
    expect((await port(s).preferencesGet()).plan_view).toBe('graph')
    expect(await codeOf(p.preferencesUpdate({ plan_view: 'tree' as never }))).toBe('invalid')
  })
})

describe('web adapter: a miss counts once a session (D-113)', () => {
  const answer = (p: WebPort, session: string, event: string, value: number) =>
    p.attemptSubmit({ session_id: session, client_event: event, answer: { kind: 'numeric', value } })
  const begin = async (p: WebPort, thread: string, session: string) => {
    await p.threadCreate({ id: thread, subject: 'math', title: 'Sine', kind: 'lesson', topic: 'sine' })
    await p.sessionBegin({ thread_id: thread, session_id: session, pack_id: 'atlas.sine', pack_rev: 1, task_id: 'sine-30', mode: 'guided' })
  }

  /** What an older page kept: no mark of a counted miss, and no memory of one. */
  function older(s: MemoryStorage) {
    const all = JSON.parse(s.map.get(STORE_KEY)!)
    for (const x of Object.values(all.sessions) as { counted?: true }[]) delete x.counted
    all.reviews = []
    s.map.set(STORE_KEY, JSON.stringify(all))
  }

  it('a miss after the update counts although a later card hides the old one', async () => {
    const s = new MemoryStorage()
    const c = clock()
    const p = port(s, c)
    await begin(p, 't-1', 's-1')
    await answer(p, 's-1', 'e-1', 0.9)
    older(s)
    const q = port(s, c)
    c.jump(DAY)
    await begin(q, 't-2', 's-2')
    await answer(q, 's-2', 'e-2', 0.5)
    expect(stored(s).data.reviews[0].memory.last_grade).toBe('first_try')
    expect(stored(s).data.sessions['s-2'].counted).toBeUndefined()
    c.jump(DAY)
    await answer(q, 's-1', 'e-3', 0.8)
    const card = stored(s).data.reviews[0].memory
    expect(card).toMatchObject({ last_grade: 'not_yet', lapses: 1, reps: 2 })
    expect(stored(s).data.sessions['s-1'].counted).toBe(true)
    // Once: another miss, a retry and the right answer add nothing, also after a reload.
    await answer(q, 's-1', 'e-4', 0.7)
    await answer(q, 's-1', 'e-4', 0.7)
    await answer(port(s, c), 's-1', 'e-5', 0.5)
    expect(stored(s).data.reviews[0].memory).toEqual(card)
  })

  it('the mark travels with a backup and is true or absent', async () => {
    const s = new MemoryStorage()
    let text = ''
    const p = port(s, clock(), { download: (_n, t) => (text = t) })
    await begin(p, 't-1', 's-1')
    await answer(p, 's-1', 'e-1', 0.9)
    await p.backupExport()
    const fresh = new MemoryStorage()
    const q = port(fresh)
    const preview = await q.backupPreview({ text, bytes: text.length })
    await q.backupRestore({ token: preview!.token, mode: 'merge' })
    expect(stored(fresh).data.sessions).toEqual(stored(s).data.sessions)
    const catalog = await p.packList()
    const { data } = stored(s)
    expect(() => validateData(core, catalog, data)).not.toThrow()
    for (const bad of [false, null, 1]) {
      const wrong = structuredClone(data)
      wrong.sessions['s-1'].counted = bad
      expect(() => validateData(core, catalog, wrong)).toThrow(PortError)
    }
  })

  it('version 1 data: an open session with a miss writes no card at the upgrade', async () => {
    const s = new MemoryStorage()
    const p = port(s)
    await begin(p, 't-1', 's-1')
    await answer(p, 's-1', 'e-1', 0.9)
    older(s)
    const { format, data } = stored(s)
    const { reviews: _r, review_answers: _a, evidence: _e, folders: _f, goals: _g, task_marks: _t, ...rest } = data
    for (const t of rest.threads) {
      delete t.pinned
      delete t.chat_mode
    }
    s.map.set(STORE_KEY, JSON.stringify({ format, version: 1, ...rest }))
    const q = port(s)
    await q.noteSave({ id: 'n-1', body: 'x' })
    expect(stored(s).data.reviews).toEqual([])
    await answer(q, 's-1', 'e-2', 0.8)
    expect(stored(s).data.reviews[0].memory).toMatchObject({ last_grade: 'not_yet', lapses: 1 })
  })
})

describe('web adapter: version 1 data and backups', () => {
  it('upgrades version 1 data and derives the review memory from its sessions', async () => {
    const s = new MemoryStorage()
    const p = port(s)
    await solvedSine(p, { confidence: 3, reasoning: '' })
    const v2 = stored(s)
    const { reviews: _r, review_answers: _a, evidence: _e, folders: _f, goals: _g, task_marks: _t, ...rest } = v2.data
    for (const r of Object.values(rest.runs) as Record<string, unknown>[]) delete r.packs
    for (const t of rest.threads) {
      delete t.pinned
      delete t.chat_mode
    }
    s.map.set(STORE_KEY, JSON.stringify({ format: v2.format, version: 1, ...rest }))
    const q = await port(s).reviewQueue({})
    expect(q.next_due_utc).not.toBeNull()
    // The first write stores the current version.
    await port(s).noteSave({ id: 'n-1', body: 'x' })
    const up = stored(s)
    expect(up.version).toBe(6)
    // The memory the core derives from the sessions is the memory the version 2 store kept.
    expect(up.data.reviews).toEqual(_r)
  })

  it('a backup keeps reviews, review answers and evidence', async () => {
    const s = new MemoryStorage()
    const c = clock()
    let text = ''
    const p = port(s, c, { download: (_n, t) => (text = t) })
    await solvedSine(p)
    c.jump(3 * DAY)
    const item = (await p.reviewQueue({})).items[0]
    await p.reviewAnswer({ pack_id: item.pack, pack_rev: item.pack_rev, task_id: item.task, kind: item.kind, variant: item.variant, client_event: 'rv-b', answer: { kind: 'numeric', value: 0.5 }, evidence: { reasoning: 'same as before' } })
    await p.backupExport()
    const file = JSON.parse(text)
    expect(file.version).toBe(6)

    const fresh = new MemoryStorage()
    const q = port(fresh, c)
    const preview = await q.backupPreview({ text, bytes: text.length })
    await q.backupRestore({ token: preview!.token, mode: 'replace' })
    const d = stored(fresh).data
    expect(Object.keys(d.review_answers)).toEqual(['rv-b'])
    expect(Object.keys(d.evidence)).toHaveLength(2)
    expect(d.reviews).toHaveLength(1)

    // A tampered evidence record naming no answer is refused.
    const bad = JSON.parse(text)
    bad.data.evidence['attempt:a-0000000000000000000000000000000000000000'] = { attempt_id: 'a-0000000000000000000000000000000000000000', topic: 'atlas.sine', confidence: 3, recorded_utc: 1 }
    expect(await codeOf(port(new MemoryStorage(), c).backupPreview({ text: JSON.stringify(bad), bytes: 10 }))).toBe('not_backup')

    // Merging into data that has the same history adds nothing twice.
    const again = port(s, c)
    const merged = await again.backupPreview({ text, bytes: text.length })
    await again.backupRestore({ token: merged!.token, mode: 'merge' })
    expect(Object.keys(stored(s).data.review_answers)).toEqual(['rv-b'])
  })
})

describe('web adapter: merging and validating backups (review 04ui S1 to S6)', () => {
  /** Two devices with the same lesson history and a due review item; the first has answered nothing yet. */
  async function twoDevices() {
    const c = clock()
    const a = new MemoryStorage()
    await solvedSine(port(a, c))
    const b = new MemoryStorage()
    for (const [k, v] of a.map) b.map.set(k, v)
    c.jump(3 * DAY)
    const item = (await port(a, c).reviewQueue({})).items[0]
    const base = { pack_id: item.pack, pack_rev: item.pack_rev, task_id: item.task, kind: item.kind, variant: item.variant }
    return { c, a, b, base }
  }
  async function exported(s: KeyValue, c: ReturnType<typeof clock>) {
    let text = ''
    await port(s, c, { download: (_n, t) => (text = t) }).backupExport()
    return text
  }
  const right = { kind: 'numeric' as const, value: 0.5 }
  const wrong = { kind: 'numeric' as const, value: 0.866 }
  const ev = (event: string) => `attempt:${reviewAttemptId(event)}`

  it('S1 and S3: evidence of another answer under the same event is not attached, and the conflict is reported', async () => {
    const { c, a, b, base } = await twoDevices()
    await port(a, c).reviewAnswer({ ...base, client_event: 'rv-1', answer: right, evidence: { confidence: 5 } })
    await port(b, c).reviewAnswer({ ...base, client_event: 'rv-1', answer: wrong })
    const text = await exported(a, c)
    const p = port(b, c)
    const preview = await p.backupPreview({ text, bytes: text.length })
    expect(preview!.conflicts.review_answers).toEqual(['rv-1'])
    expect(preview!.conflicts.total).toBeGreaterThanOrEqual(1)
    await p.backupRestore({ token: preview!.token, mode: 'merge' })
    const d = stored(b).data
    expect(d.review_answers['rv-1'].grade).toBe('not_yet')
    // The backup's confidence 5 is not paired with the local wrong answer.
    expect(d.evidence[ev('rv-1')]).toBeUndefined()
    // A retry of the local answer without evidence still replays.
    expect((await port(b, c).reviewAnswer({ ...base, client_event: 'rv-1', answer: wrong })).replayed).toBe(true)
  })

  it('S3: a review answer and its evidence a backup adds are counted, an equal one adds evidence only', async () => {
    const { c, a, b, base } = await twoDevices()
    await port(a, c).reviewAnswer({ ...base, client_event: 'rv-1', answer: right, evidence: { confidence: 5 } })
    const text = await exported(a, c)
    const p = port(b, c)
    const preview = await p.backupPreview({ text, bytes: text.length })
    expect(preview!.conflicts.review_answers).toEqual([])
    expect(preview!.conflicts.evidence).toEqual([])
    expect(preview!.merge_adds.attempts).toBe(1)
    expect(preview!.incoming.attempts).toBeGreaterThan(preview!.current.attempts)
    await p.backupRestore({ token: preview!.token, mode: 'merge' })
    expect(stored(b).data.evidence[ev('rv-1')].confidence).toBe(5)

    // The same answer on both sides with other evidence: the evidence is the conflict, local stays.
    const { c: c2, a: a2, b: b2, base: base2 } = await twoDevices()
    await port(a2, c2).reviewAnswer({ ...base2, client_event: 'rv-1', answer: right, evidence: { confidence: 5 } })
    // The other device holds the same record (same time) with other evidence.
    const edited = JSON.parse(a2.map.get(STORE_KEY)!)
    edited.evidence[ev('rv-1')].confidence = 2
    b2.map.set(STORE_KEY, JSON.stringify(edited))
    const t2 = await exported(a2, c2)
    const q = port(b2, c2)
    const pv = await q.backupPreview({ text: t2, bytes: t2.length })
    expect(pv!.conflicts.review_answers).toEqual([])
    expect(pv!.conflicts.evidence).toEqual([ev('rv-1')])
    expect(pv!.conflicts.total).toBe(1)
    await q.backupRestore({ token: pv!.token, mode: 'merge' })
    expect(stored(b2).data.evidence[ev('rv-1')].confidence).toBe(2)
  })

  it('S2: evidence must name an answered run item and carry a bounded topic', async () => {
    const s = new MemoryStorage()
    const c = clock()
    const p = port(s, c, { download: () => undefined })
    await p.threadCreate({ id: 't-mixed', subject: 'math', title: 'Mixed check', kind: 'lesson', topic: 'mixed' })
    await p.mixedCheckStart({ run_id: 'r-1', thread_id: 't-mixed', kind: 'exam', packs: [{ pack_id: 'atlas.sine', pack_rev: 1 }], per_pack: 2, seed: 7 })
    await p.runAnswer({ run_id: 'r-1', answer: { kind: 'numeric', value: 1 }, evidence: { confidence: 2 } })
    const text = await exported(s, c)
    const file = JSON.parse(text)
    const good = Object.entries(file.data.evidence)
    expect(good.map(([k]) => k)).toEqual(['run:r-1:0'])
    const tamper = async (edit: (e: Record<string, unknown>, ev: Record<string, unknown>) => void) => {
      const f = JSON.parse(text)
      edit(f.data.evidence['run:r-1:0'], f.data.evidence)
      return codeOf(port(new MemoryStorage(), c).backupPreview({ text: JSON.stringify(f), bytes: 10 }))
    }
    // The second item is not answered yet; a far one never was.
    expect(await tamper((e, all) => { all['run:r-1:1'] = { ...e, item: 1 }; delete all['run:r-1:0'] })).toBe('not_backup')
    expect(await tamper((e, all) => { all['run:r-1:9999'] = { ...e, item: 9999 }; delete all['run:r-1:0'] })).toBe('not_backup')
    expect(await tamper((e) => { e.topic = '' })).toBe('not_backup')
    expect(await tamper((e) => { e.topic = 'x'.repeat(5000) })).toBe('not_backup')
    // The untouched file still restores.
    const ok = port(new MemoryStorage(), c)
    expect((await ok.backupPreview({ text, bytes: text.length }))!.token).toBeTruthy()
  })

  it('S5: a reserved id never becomes the prototype of an id-keyed map', async () => {
    const p = port(new MemoryStorage())
    expect(await codeOf(p.reviewAnswer({ pack_id: 'atlas.sine', pack_rev: 1, task_id: 'sine-30', kind: 'review', variant: 0, client_event: '__proto__', answer: right }))).toBe('invalid')
    const { c, a } = await twoDevices()
    const text = await exported(a, c)
    const f = JSON.parse(text)
    f.data.review_answers = JSON.parse('{"__proto__":{"client_event":"__proto__"}}')
    expect(await codeOf(port(new MemoryStorage(), c).backupPreview({ text: JSON.stringify(f), bytes: 10 }))).toBe('not_backup')
  })

  it('S6: only the schemas that exist are restored', async () => {
    const { c, a } = await twoDevices()
    const f = JSON.parse(await exported(a, c))
    for (const version of [1.5, 0, -1, 2.0000001, 6.0000001]) {
      const code = await codeOf(port(new MemoryStorage(), c).backupPreview({ text: JSON.stringify({ ...f, version }), bytes: 10 }))
      expect(code).toBe(version > 6 ? 'unsupported_version' : 'not_backup')
    }
  })
})

describe('web adapter: the validation cache (review 04ui L4)', () => {
  it('L4: whole-history checks are remembered once per kind, not once per history', async () => {
    const s = new MemoryStorage()
    const p = port(s)
    await solvedSine(p)
    const { format: _f, version: _v, data } = stored(s)
    const catalog = [...(await p.packList()), await p.labPack()]
    const cache = new Map<string, unknown>()
    let queueChecks = 0
    const counted = { ...core, reviewQueue: (r: string) => (queueChecks++, core.reviewQueue(r)) } as CoreBindings
    validateData(counted, catalog, data, cache)
    // The same history is not checked again.
    validateData(counted, catalog, data, cache)
    expect(queueChecks).toBe(1)
    // Each new history replaces the last one in the cache: no entry holds the history text.
    for (let i = 0; i < 5; i++) validateData(counted, catalog, { ...data, last_saved_utc: data.last_saved_utc + i + 1 }, cache)
    expect(queueChecks).toBe(6)
    const history = JSON.stringify({ reviews: data.reviews, review_answers: Object.values(data.review_answers), now: data.last_saved_utc })
    expect([...cache.keys()].some((k) => k.includes(history))).toBe(false)
    const requestKeys = [...cache.keys()].filter((k) => k.startsWith('last-request'))
    expect(requestKeys).toHaveLength(2)
  })
})

describe('web adapter: task versions', () => {
  // The built-in packs have no other versions yet: a stand-in core names one, and takes the
  // number back out before the real one grades.
  function versioned(n: number) {
    const sent: (number | undefined)[] = []
    const stand: CoreBindings = {
      ...core,
      reviewQueue: (req) => {
        const q = JSON.parse(req) as { review_answers: { variant?: number }[] }
        for (const a of q.review_answers) delete a.variant
        const out = JSON.parse(core.reviewQueue(JSON.stringify(q))) as { ok?: { items: object[] } }
        if (out.ok && n) out.ok.items = out.ok.items.map((i) => ({ ...i, variant: n }))
        return JSON.stringify(out)
      },
      reviewAnswer: (req) => {
        const { variant, recorded, ...rest } = JSON.parse(req) as { variant?: number; recorded?: { record: { variant?: number } } }
        sent.push(variant)
        if (recorded) delete recorded.record.variant
        return core.reviewAnswer(JSON.stringify({ ...rest, ...(recorded ? { recorded } : {}) }))
      },
    }
    return { stand, sent }
  }

  for (const n of [0, 2]) {
    it(`grades and stores version ${n}, and a retry names the same one`, async () => {
      const { stand, sent } = versioned(n)
      const s = new MemoryStorage()
      const c = clock()
      const p = createWebPort({ core: stand, storage: s, now: c.now })
      await solvedSine(p)
      c.jump(3 * DAY)
      const item = (await p.reviewQueue({})).items[0]
      expect(item.variant).toBe(n)
      const request = { pack_id: item.pack, pack_rev: item.pack_rev, task_id: item.task, kind: item.kind, variant: item.variant, client_event: 'rv-v', answer: { kind: 'numeric' as const, value: 0.5 } }
      await p.reviewAnswer(request)
      expect((await p.reviewAnswer(request)).replayed).toBe(true)
      expect(sent).toEqual([n || undefined, n || undefined])
      const record = stored(s).data.review_answers['rv-v']
      if (n) expect(record.variant).toBe(n)
      else expect(record).not.toHaveProperty('variant')
    })
  }
})

// Web adapter on the real atlas-web module (initSync) and an in-memory storage.
import { readFileSync } from 'node:fs'
import { beforeAll, describe, expect, it } from 'vitest'
import * as wasm from '../wasm/pkg/atlas_web.js'
import { PortError } from './port'
import { BACKUP_FORMAT, STORE_KEY, createWebPort, type CoreBindings, type KeyValue, type WebPort } from './webstore'

beforeAll(() => {
  wasm.initSync({ module: readFileSync(new URL('../wasm/pkg/atlas_web_bg.wasm', import.meta.url)) })
})

const core = wasm as unknown as CoreBindings

class MemoryStorage implements KeyValue {
  map = new Map<string, string>()
  failWith: string | null = null
  getItem(k: string) {
    return this.map.get(k) ?? null
  }
  setItem(k: string, v: string) {
    if (this.failWith) throw new DOMException('no room', this.failWith)
    this.map.set(k, v)
  }
  removeItem(k: string) {
    this.map.delete(k)
  }
}

let clock = 1_700_000_000_000
const now = () => (clock += 1000)

function port(storage: KeyValue | null = new MemoryStorage(), extra: { download?: (n: string, t: string) => void } = {}): WebPort {
  let n = 0
  return createWebPort({ core, storage, now, token: () => `tok-${++n}`, ...extra })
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

async function sineSession(p: WebPort, session = 's-sine.sine-30.guided') {
  await p.threadCreate({ id: 't-sine', subject: 'math', title: 'Sine and the unit circle', kind: 'lesson', topic: 'sine' })
  return p.sessionBegin({ thread_id: 't-sine', session_id: session, pack_id: 'atlas.sine', pack_rev: 1, task_id: 'sine-30', mode: 'guided' })
}

/** A port with one wrong and one right answer in the sine thread, and its backup text. */
async function withHistory() {
  const storage = new MemoryStorage()
  let text = ''
  const p = port(storage, { download: (_n, t) => (text = t) })
  await sineSession(p)
  await p.attemptSubmit({ session_id: 's-sine.sine-30.guided', client_event: 'e-wrong', answer: { kind: 'numeric', value: 0.9 } })
  await p.attemptSubmit({ session_id: 's-sine.sine-30.guided', client_event: 'e-right', answer: { kind: 'numeric', value: 0.5 } })
  await p.noteSave({ id: 'n-t-sine', topic: 'sine', thread_id: 't-sine', body: 'sin 30° is one half' })
  await p.backupExport()
  return { storage, p, text }
}

describe('web adapter: grading and idempotent submit', () => {
  it('grades through the core and keeps the receipt as a system message', async () => {
    const { p } = await withHistory()
    const detail = await p.threadOpen({ thread_id: 't-sine' })
    const receipts = detail.messages.filter((m) => m.attempt_id)
    expect(receipts).toHaveLength(2)
    expect((receipts[0].attachment as { correct: boolean }).correct).toBe(false)
    expect((receipts[1].attachment as { correct: boolean }).correct).toBe(true)
  })

  it('idempotent: a retry with the same client event records one attempt', async () => {
    const p = port()
    await sineSession(p)
    const req = { session_id: 's-sine.sine-30.guided', client_event: 'e-once', answer: { kind: 'numeric', value: 0.9 } } as const
    const first = await p.attemptSubmit(req)
    const again = await p.attemptSubmit(req)
    expect(first.replayed).toBe(false)
    expect(again.replayed).toBe(true)
    expect(again.receipt.attempt_id).toBe(first.receipt.attempt_id)
    expect((await p.storeStatus()).inventory.attempts).toBe(1)
  })

  it('idempotent: a double click (two calls at once) records one attempt', async () => {
    const p = port()
    await sineSession(p)
    const req = { session_id: 's-sine.sine-30.guided', client_event: 'e-double', answer: { kind: 'numeric', value: 0.5 } } as const
    const [a, b] = await Promise.all([p.attemptSubmit(req), p.attemptSubmit(req)])
    expect(a.receipt.attempt_id).toBe(b.receipt.attempt_id)
    expect([a.replayed, b.replayed].sort()).toEqual([false, true])
    expect((await p.storeStatus()).inventory.attempts).toBe(1)
  })

  it('idempotent: a retry after a failed write records one attempt', async () => {
    const storage = new MemoryStorage()
    const p = port(storage)
    await sineSession(p)
    const req = { session_id: 's-sine.sine-30.guided', client_event: 'e-retry', answer: { kind: 'numeric', value: 0.5 } } as const
    storage.failWith = 'QuotaExceededError'
    expect(await codeOf(p.attemptSubmit(req))).toBe('storage_full')
    expect((await p.storeStatus()).inventory.attempts).toBe(0)
    storage.failWith = null
    const ok = await p.attemptSubmit(req)
    expect(ok.replayed).toBe(false)
    await p.attemptSubmit(req)
    expect((await p.storeStatus()).inventory.attempts).toBe(1)
  })

  it('refuses the same event with another answer as a conflict', async () => {
    const p = port()
    await sineSession(p)
    await p.attemptSubmit({ session_id: 's-sine.sine-30.guided', client_event: 'e-1', answer: { kind: 'numeric', value: 0.9 } })
    expect(await codeOf(p.attemptSubmit({ session_id: 's-sine.sine-30.guided', client_event: 'e-1', answer: { kind: 'numeric', value: 0.5 } }))).toBe(
      'conflict',
    )
  })
})

describe('web adapter: browser storage', () => {
  it('keeps attempts and notes across a restart', async () => {
    const { storage } = await withHistory()
    const again = port(storage)
    const status = await again.storeStatus()
    expect(status.inventory.attempts).toBe(2)
    expect((await again.noteList()).map((n) => n.body)).toEqual(['sin 30° is one half'])
  })

  it('moves damaged data aside and starts empty with a notice', async () => {
    const storage = new MemoryStorage()
    storage.map.set(STORE_KEY, '{"format":"atlas-web-store","version":1,"threads":"nope"}')
    const p = port(storage)
    expect(p.notices).toContain('corrupt')
    expect(storage.map.get(`${STORE_KEY}.damaged`)).toContain('nope')
    expect((await p.storeStatus()).inventory.threads).toBe(0)
  })

  it('refuses data from a newer version without touching it', async () => {
    const storage = new MemoryStorage()
    const raw = '{"format":"atlas-web-store","version":99}'
    storage.map.set(STORE_KEY, raw)
    const p = port(storage)
    expect(await codeOf(p.noteSave({ id: 'n-1', body: 'x' }))).toBe('unsupported_version')
    expect(storage.map.get(STORE_KEY)).toBe(raw)
  })

  it('maps a full storage to storage_full and other write errors to write_failed', async () => {
    const storage = new MemoryStorage()
    const p = port(storage)
    storage.failWith = 'QuotaExceededError'
    expect(await codeOf(p.noteSave({ id: 'n-1', body: 'x' }))).toBe('storage_full')
    storage.failWith = 'SecurityError'
    expect(await codeOf(p.noteSave({ id: 'n-1', body: 'x' }))).toBe('write_failed')
    expect(await p.noteList()).toEqual([])
  })
})

describe('web adapter: restore validates every field', () => {
  async function previewCode(text: string) {
    const p = port()
    return codeOf(p.backupPreview({ text, bytes: text.length }))
  }

  function tamper(text: string, f: (d: Record<string, any>) => void): string {
    const file = JSON.parse(text)
    f(file.data)
    return JSON.stringify(file)
  }

  it('previews and replaces from a valid backup', async () => {
    const { text } = await withHistory()
    const p = port()
    const preview = await p.backupPreview({ text, bytes: text.length })
    expect(preview?.incoming.attempts).toBe(2)
    const done = await p.backupRestore({ token: preview!.token, mode: 'replace' })
    expect(done.inventory.attempts).toBe(2)
  })

  it('refuses unknown fields at every level', async () => {
    const { text } = await withHistory()
    const file = JSON.parse(text)
    expect(await previewCode(JSON.stringify({ ...file, extra: 1 }))).toBe('not_backup')
    expect(await previewCode(tamper(text, (d) => (d.extra = 1)))).toBe('not_backup')
    expect(await previewCode(tamper(text, (d) => (d.threads[0].extra = 1)))).toBe('not_backup')
    expect(await previewCode(tamper(text, (d) => (d.messages[0].extra = 1)))).toBe('not_backup')
  })

  it('refuses preferences the preferences update would refuse', async () => {
    const { text } = await withHistory()
    expect(await previewCode(tamper(text, (d) => (d.preferences = { theme: 'neon' })))).toBe('not_backup')
    expect(await previewCode(tamper(text, (d) => (d.preferences = { mode: 'exam' })))).toBe('not_backup')
    expect(await previewCode(tamper(text, (d) => (d.preferences = { skills_off: ['bad id!'] })))).toBe('not_backup')
    // The audit skill cannot be turned off, by an update or a backup (review 02, correctness 7).
    expect(await previewCode(tamper(text, (d) => (d.preferences = { skills_off: ['audit'] })))).toBe('not_backup')
    expect(await codeOf(port().preferencesUpdate({ skills_off: ['audit'] }))).toBe('invalid')
  })

  it('refuses a thread without a valid topic and a state naming another thread’s session', async () => {
    const { text } = await withHistory()
    expect(await previewCode(tamper(text, (d) => (d.threads[0].topic = null)))).toBe('not_backup')
    expect(await previewCode(tamper(text, (d) => (d.threads[0].topic = 'x\u0000')))).toBe('not_backup')
    const other = tamper(text, (d) => {
      d.threads.push({ ...d.threads[0], id: 't-other', topic: 'other' })
      d.states['t-other'] = { thread_id: 't-other', session_id: 's-sine.sine-30.guided', note: '', draft: '', scene: null, view: null, seq: 1, updated_utc: 1 }
    })
    expect(await previewCode(other)).toBe('not_backup')
  })

  it('refuses unknown message kinds and statuses', async () => {
    const { text } = await withHistory()
    expect(await previewCode(tamper(text, (d) => (d.messages[0].kind = 'admin')))).toBe('not_backup')
    expect(await previewCode(tamper(text, (d) => (d.messages[0].status = 'pending')))).toBe('not_backup')
  })

  it('refuses a receipt the core did not issue for that session', async () => {
    const { text } = await withHistory()
    // A wrong answer re-labelled as correct.
    expect(await previewCode(tamper(text, (d) => (d.messages[0].attachment.correct = true)))).toBe('not_backup')
    // A receipt for an attempt that no session holds.
    expect(await previewCode(tamper(text, (d) => (d.messages[0].attempt_id = 'a-forged')))).toBe('not_backup')
    // The same receipt twice.
    expect(
      await previewCode(
        tamper(text, (d) => {
          d.messages.push({ ...d.messages[0], ordinal: d.messages.length + 1 })
        }),
      ),
    ).toBe('not_backup')
    // A session whose record disagrees with its snapshot.
    expect(await previewCode(tamper(text, (d) => (d.sessions['s-sine.sine-30.guided'].mode = 'exam')))).toBe('not_backup')
  })

  it('refuses a backup from a newer version with its own code', async () => {
    const { text } = await withHistory()
    const file = JSON.parse(text)
    expect(await previewCode(JSON.stringify({ ...file, version: 99 }))).toBe('unsupported_version')
    expect(file.format).toBe(BACKUP_FORMAT)
  })
})

describe('web adapter: merge and the write guard', () => {
  it('merges a backup into other data and refuses nothing valid', async () => {
    const { text } = await withHistory()
    const p = port()
    await p.threadCreate({ id: 't-ohm', subject: 'physics', title: 'Ohm’s law', kind: 'lesson', topic: 'ohm' })
    const preview = await p.backupPreview({ text, bytes: text.length })
    expect(preview!.merge_adds.attempts).toBe(2)
    expect(preview!.conflicts.threads).toEqual([])
    const done = await p.backupRestore({ token: preview!.token, mode: 'merge' })
    expect(done.inventory.threads).toBe(2)
    expect(done.inventory.attempts).toBe(2)
  })

  it('skips a whole incoming thread whose session id is already used here, and reports it', async () => {
    const { text } = await withHistory()
    // Here: another thread holding the same session id as the backup's sine thread.
    const p = port()
    await p.threadCreate({ id: 't-other', subject: 'math', title: 'Other', kind: 'own', topic: null })
    await p.sessionBegin({ thread_id: 't-other', session_id: 's-sine.sine-30.guided', pack_id: 'atlas.sine', pack_rev: 1, task_id: 'sine-30', mode: 'guided' })
    const preview = await p.backupPreview({ text, bytes: text.length })
    expect(preview!.conflicts.threads).toEqual(['t-sine'])
    expect(preview!.merge_adds.threads).toBe(0)
    expect(preview!.merge_adds.attempts).toBe(0)
    const done = await p.backupRestore({ token: preview!.token, mode: 'merge' })
    expect(done.inventory.threads).toBe(1)
    // The note of the skipped thread is not added without its thread either.
    expect(await p.noteList()).toEqual([])
    // What was stored still loads.
  })

  it('never stores data that a restart would move aside', async () => {
    const storage = new MemoryStorage()
    // A core whose re-derived receipts disagree with what submit returned: the stored mix
    // would fail the start-up check, so the write is refused and nothing is stored.
    const lying: CoreBindings = {
      ...core,
      sessionReceipts: (req: string) => {
        const out = JSON.parse(core.sessionReceipts(req)) as { ok?: { receipt: { correct: boolean } }[] }
        for (const r of out.ok ?? []) r.receipt.correct = !r.receipt.correct
        return JSON.stringify(out)
      },
    }
    const p = createWebPort({ core: lying, storage, now })
    await sineSession(p)
    const before = storage.map.get(STORE_KEY)
    expect(await codeOf(p.attemptSubmit({ session_id: 's-sine.sine-30.guided', client_event: 'e-1', answer: { kind: 'numeric', value: 0.5 } }))).toBe(
      'invalid',
    )
    expect(storage.map.get(STORE_KEY)).toBe(before)
    expect((await p.storeStatus()).inventory.attempts).toBe(0)
    // Whatever was stored loads cleanly in a fresh port.
    const again = port(storage)
    expect(again.notices).toEqual([])
    expect((await again.storeStatus()).inventory.threads).toBe(1)
  })
})

describe('web adapter: the topic sidebar (MVP v2)', () => {
  /** Data or a backup as version 2 wrote it. */
  const asV2 = (file: Record<string, any>, data: Record<string, any>) => {
    file.version = 2
    delete data.folders
    delete data.goals
    delete data.task_marks
    for (const t of data.threads) {
      delete t.pinned
      delete t.chat_mode
    }
    return JSON.stringify(file)
  }

  it('reads version 2 data and backups with nothing pinned', async () => {
    const { storage, text } = await withHistory()
    const stored = JSON.parse(storage.map.get(STORE_KEY)!)
    const old = new MemoryStorage()
    old.map.set(STORE_KEY, asV2(stored, stored))
    const p = port(old)
    expect(p.notices).toEqual([])
    expect((await p.threadList())[0]).toMatchObject({ id: 't-sine', pinned: false, chat_mode: 'explain' })
    expect((await p.storeStatus()).inventory.attempts).toBe(2)
    const file = JSON.parse(text)
    const v2 = asV2(file, file.data)
    const q = port()
    const preview = await q.backupPreview({ text: v2, bytes: v2.length })
    await q.backupRestore({ token: preview!.token, mode: 'replace' })
    expect((await q.threadOpen({ thread_id: 't-sine' })).thread.chat_mode).toBe('explain')
    // The fields of version 3 do not belong in a version 2 file.
    const mixed = JSON.stringify({ ...JSON.parse(text), version: 2 })
    expect(await codeOf(q.backupPreview({ text: mixed, bytes: mixed.length }))).toBe('not_backup')
  })

  it('pins, sets the mode and keeps both after a restart', async () => {
    const storage = new MemoryStorage()
    const p = port(storage)
    for (const id of ['t-a', 't-b']) await p.threadCreate({ id, subject: 'mine', title: id, kind: 'own' })
    expect((await p.threadList()).map((t) => t.id)).toEqual(['t-b', 't-a'])
    const before = (await p.threadList())[1].updated_utc
    expect(await p.threadPin({ thread_id: 't-a', pinned: true })).toMatchObject({ pinned: true, updated_utc: before })
    await p.threadSetMode({ thread_id: 't-a', mode: 'solo' })
    const again = port(storage)
    expect((await again.threadList()).map((t) => [t.id, t.pinned, t.chat_mode])).toEqual([
      ['t-a', true, 'solo'],
      ['t-b', false, 'explain'],
    ])
    expect(await codeOf(p.threadSetMode({ thread_id: 't-a', mode: 'exam' as never }))).toBe('invalid')
    expect(await codeOf(p.threadPin({ thread_id: 't-none', pinned: true }))).toBe('not_found')
  })

  it('deletes a thread with what it owns and keeps notes and review memory', async () => {
    const { storage, p } = await withHistory()
    await p.runStart({ run_id: 'r-1', thread_id: 't-sine', kind: 'exam', pack_id: 'atlas.sine', pack_rev: 1 })
    await p.threadCreate({ id: 't-other', subject: 'mine', title: 'Other', kind: 'own' })
    const reviews = JSON.parse(storage.map.get(STORE_KEY)!).reviews
    expect(reviews).toHaveLength(1)
    await p.threadDelete({ thread_id: 't-sine' })
    expect(await codeOf(p.threadDelete({ thread_id: 't-sine' }))).toBe('not_found')
    const again = port(storage)
    expect(again.notices).toEqual([])
    expect((await again.storeStatus()).inventory).toMatchObject({ threads: 1, messages: 0, sessions: 0, attempts: 0, assessment_runs: 0, notes: 1 })
    expect((await again.noteList())[0].thread_id).toBeNull()
    expect(JSON.parse(storage.map.get(STORE_KEY)!).reviews).toEqual(reviews)
  })

  it('keeps the interface language as a preference', async () => {
    const storage = new MemoryStorage()
    const p = port(storage)
    expect((await p.preferencesGet()).locale).toBe('auto')
    await p.preferencesUpdate({ locale: 'ru' })
    expect((await port(storage).preferencesGet()).locale).toBe('ru')
    expect(await codeOf(p.preferencesUpdate({ locale: 'fr' as never }))).toBe('invalid')
  })
})

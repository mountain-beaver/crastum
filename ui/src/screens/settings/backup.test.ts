import { describe, expect, it } from 'vitest'
import { BACKUP_FORMAT, conflictKeys, defaults, parseBackup, plan, serializeBackup, summarize } from './backup'

const file = (items: unknown, extra: Record<string, unknown> = {}) =>
  JSON.stringify({ format: BACKUP_FORMAT, version: 1, items, ...extra })

describe('parseBackup', () => {
  it('reads known keys and counts what it ignores', () => {
    const r = parseBackup(file({ grid: false, mode: 'solo', unknown: 1, theme: 'purple' }))
    expect(r).toEqual({ ok: true, items: { grid: false, mode: 'solo' }, ignored: 2 })
  })

  it('keeps only known skill ids and unique entries', () => {
    const r = parseBackup(file({ 'skills.off': ['hint', 'hint', 'nope', 7] }))
    expect(r.ok && r.items['skills.off']).toEqual(['hint'])
  })

  it('drops bad list entries and keeps the good ones', () => {
    const good = { id: 'b', name: 'y.txt', text: 'hello', added: Date.UTC(2026, 11, 16) }
    const r = parseBackup(
      file({
        'library.imported': [
          { id: 'a', name: 'x.txt', text: 5, added: Date.UTC(2026, 11, 16) },
          good,
          { ...good, name: 'again.txt' },
          { ...good, id: 'c', name: 'n'.repeat(201) },
          { ...good, id: 'd', added: 1e20 },
          { ...good, id: 'e', added: 5 },
        ],
        'library.notes': [
          { id: 'a', topic: 'no-such-topic', text: 'x' },
          { id: 'n', topic: 'sine', text: 'ok' },
          { id: 'n', topic: 'ohm', text: 'same id' },
        ],
      }),
    )
    expect(r.ok && r.items['library.imported']).toEqual([good])
    expect(r.ok && r.items['library.notes']).toEqual([{ id: 'n', topic: 'sine', text: 'ok' }])
    expect(r.ok && r.ignored).toBe(5 + 2)
  })

  it('never stores an added value that makes a Date invalid', () => {
    const r = parseBackup(file({ 'library.imported': [{ id: 'a', name: 'x', text: 'y', added: 8.64e15 + 1 }] }))
    expect(r.ok && r.items['library.imported']).toEqual([])
  })

  it('fails closed with a reason', () => {
    expect(parseBackup('nope')).toEqual({ ok: false, reason: 'not-json' })
    expect(parseBackup('[]')).toEqual({ ok: false, reason: 'not-backup' })
    expect(parseBackup(JSON.stringify({ format: 'other', version: 1, items: {} }))).toEqual({ ok: false, reason: 'not-backup' })
    expect(parseBackup(file({ grid: true }, { version: 2 }))).toEqual({ ok: false, reason: 'newer' })
    expect(parseBackup(file({ grid: 'yes' }))).toEqual({ ok: false, reason: 'empty' })
    expect(parseBackup('{}', 17 * 1024 * 1024)).toEqual({ ok: false, reason: 'too-large' })
  })

  it('does not let a prototype key through', () => {
    const r = parseBackup('{"format":"atlas-backup","version":1,"items":{"__proto__":{"grid":true},"grid":true}}')
    expect(r.ok && Object.keys(r.items)).toEqual(['grid'])
  })
})

describe('import plans', () => {
  const current = { grid: false, mode: 'guided' } as const
  const incoming = { grid: true, 'skills.off': ['hint'] }

  it('finds conflicts only where both hold different values', () => {
    expect(conflictKeys(current, incoming)).toEqual(['grid'])
    expect(conflictKeys({}, incoming)).toEqual([])
  })

  it('merge adds only what is missing', () => {
    expect(plan(current, incoming, 'merge')).toEqual({ 'skills.off': ['hint'] })
  })

  it('replace makes the backup the whole state', () => {
    const out = plan(current, incoming, 'replace')
    expect(out.grid).toBe(true)
    expect(out['skills.off']).toEqual(['hint'])
    expect(out.mode).toBe('guided')
    expect(out['library.imported']).toEqual([])
    expect(Object.keys(out).sort()).toEqual(Object.keys(defaults()).sort())
  })
})

describe('serializeBackup and summarize', () => {
  it('round-trips through parseBackup', () => {
    const text = serializeBackup({ grid: false, 'skills.off': ['hint'] }, new Date(Date.UTC(2026, 11, 16)))
    const r = parseBackup(text)
    expect(r.ok && r.items).toEqual({ grid: false, 'skills.off': ['hint'] })
    expect(JSON.parse(text).exported).toBe('2026-12-16T00:00:00.000Z')
  })

  it('counts items', () => {
    expect(summarize({ grid: true, theme: 'dark', 'skills.off': ['a', 'b'] })).toEqual({
      settings: 2,
      skillsOff: 2,
      imported: 0,
      notes: 0,
    })
  })
})

// The interface languages an earlier build of the web copy does not know: they never stand where
// it reads, so it neither loses the learner's data nor refuses a backup.
import { readFileSync } from 'node:fs'
import { beforeAll, describe, expect, it } from 'vitest'
import * as wasm from '../wasm/pkg/atlas_web.js'
import type { Locale, RestoreMode } from './wire'
import { PortError } from './port'
import { STORE_KEY, createWebPort, type CoreBindings, type KeyValue, type WebPort } from './webstore'
import { LANGUAGE_KEY } from './webstore-language'

beforeAll(() => {
  wasm.initSync({ module: readFileSync(new URL('../wasm/pkg/atlas_web_bg.wasm', import.meta.url)) })
})

class MemoryStorage implements KeyValue {
  map = new Map<string, string>()
  /** Keys that cannot be written. */
  full: string[] = []
  getItem = (k: string) => this.map.get(k) ?? null
  setItem(k: string, v: string) {
    if (this.full.includes(k)) throw new DOMException('no room', 'QuotaExceededError')
    this.map.set(k, v)
  }
  removeItem = (k: string) => void this.map.delete(k)
}

const NEW = ['de', 'es', 'pt-BR'] as const
const core = wasm as unknown as CoreBindings
let clock = 1_700_000_000_000
let saved = ''
const port = (storage: KeyValue | null): WebPort => createWebPort({ core, storage, now: () => (clock += 1000), download: (_n, text) => (saved = text) })
const localeOf = async (p: WebPort) => (await p.preferencesGet()).locale
const stored = (s: MemoryStorage) => JSON.parse(s.map.get(STORE_KEY)!) as { preferences: Record<string, unknown> }

/** What a build before the new languages does with the stored preferences (`checkPrefs` of commit 004f4ed): anything it refuses makes it move all data aside. */
function oldBuildRefuses(preferences: Record<string, unknown>): string[] {
  const bad: string[] = []
  for (const [k, v] of Object.entries(preferences)) {
    if (k === 'theme' && (v === 'dark' || v === 'light' || v === 'auto')) continue
    if (k === 'grid' && typeof v === 'boolean') continue
    if (k === 'mode' && (v === 'guided' || v === 'solo')) continue
    if (k === 'skills_off' && Array.isArray(v)) continue
    if (k === 'plan_view' && (v === 'list' || v === 'graph')) continue
    if (k === 'locale' && (v === 'auto' || v === 'en' || v === 'ru')) continue
    bad.push(k)
  }
  return bad
}

async function backup(p: WebPort): Promise<string> {
  await p.backupExport()
  return saved
}

async function restore(p: WebPort, text: string, mode: RestoreMode): Promise<string[]> {
  const preview = await p.backupPreview({ text, bytes: text.length })
  await p.backupRestore({ token: preview!.token, mode })
  return preview!.conflicts.preferences
}

describe('a language only this browser knows', () => {
  it('is kept beside the store, where an earlier build passes over it', async () => {
    for (const l of NEW) {
      const s = new MemoryStorage()
      await port(s).preferencesUpdate({ locale: 'ru' })
      expect((await port(s).preferencesUpdate({ locale: l, theme: 'light' })).locale).toBe(l)
      expect(await localeOf(port(s))).toBe(l)
      expect(stored(s).preferences).toEqual({ theme: 'light' })
      expect(oldBuildRefuses(stored(s).preferences)).toEqual([])
      expect(oldBuildRefuses({ locale: l })).toEqual(['locale'])
      expect(s.map.has(`${STORE_KEY}.damaged`)).toBe(false)
    }
  })

  it('gives way to a choice made later in an earlier build, for good', async () => {
    const s = new MemoryStorage()
    await port(s).preferencesUpdate({ theme: 'light', locale: 'de' })
    s.map.set(STORE_KEY, JSON.stringify({ ...stored(s), preferences: { theme: 'light', locale: 'en' } }))
    const p = port(s)
    expect(await localeOf(p)).toBe('en')
    await restore(p, await backup(port(new MemoryStorage())), 'replace')
    expect(await localeOf(p)).toBe('auto')
  })

  it('goes away when a shared language or Auto is chosen', async () => {
    for (const l of ['auto', 'en', 'ru'] as Locale[]) {
      const s = new MemoryStorage()
      const p = port(s)
      await p.preferencesUpdate({ locale: 'es' })
      await p.preferencesUpdate({ locale: 'es' })
      expect((await p.preferencesUpdate({ locale: l })).locale).toBe(l)
      expect(s.map.has(LANGUAGE_KEY)).toBe(false)
      expect(await localeOf(port(s))).toBe(l)
    }
  })

  it('reads as Auto when it is not a language, and other values are refused', async () => {
    for (const wrong of ['fr', 'ru', '', '{']) {
      const s = new MemoryStorage()
      s.map.set(LANGUAGE_KEY, wrong)
      expect(await localeOf(port(s)), wrong).toBe('auto')
    }
    for (const wrong of ['fr', 'pt', 'DE', null, 5])
      await expect(port(null).preferencesUpdate({ locale: wrong as never }), String(wrong)).rejects.toBeInstanceOf(PortError)
  })

  it('lasts for the tab without browser storage', async () => {
    const p = port(null)
    await p.preferencesUpdate({ locale: 'pt-BR' })
    expect(await localeOf(p)).toBe('pt-BR')
  })

  it('keeps the old choice when either write fails', async () => {
    for (const key of [LANGUAGE_KEY, STORE_KEY]) {
      const s = new MemoryStorage()
      const p = port(s)
      await p.preferencesUpdate({ locale: 'ru' })
      s.full = [key]
      await expect(p.preferencesUpdate({ locale: 'de' })).rejects.toMatchObject({ code: 'storage_full' })
      s.full = []
      expect([await localeOf(p), await localeOf(port(s))], key).toEqual(['ru', 'ru'])
      expect(s.map.has(LANGUAGE_KEY)).toBe(false)
    }
  })
})

describe('a backup', () => {
  it('leaves the language out, and the other side keeps its own', async () => {
    for (const l of NEW) {
      const a = port(new MemoryStorage())
      await a.preferencesUpdate({ theme: 'light', locale: l })
      const text = await backup(a)
      expect(text).not.toContain(l === 'pt-BR' ? 'pt-BR' : `"${l}"`)
      expect(oldBuildRefuses(JSON.parse(text).data.preferences)).toEqual([])
      const b = port(new MemoryStorage())
      await b.preferencesUpdate({ locale: 'ru' })
      expect(await restore(b, text, 'merge')).toEqual([])
      expect(await localeOf(b)).toBe('ru')
      for (const mode of ['replace', 'merge', 'replace'] as const) {
        await restore(a, text, mode)
        expect(await localeOf(a), mode).toBe(l)
      }
    }
  })

  it('that names a language conflicts in a merge and decides in a replace', async () => {
    const other = port(new MemoryStorage())
    await other.preferencesUpdate({ locale: 'ru' })
    const text = await backup(other)
    const s = new MemoryStorage()
    const p = port(s)
    await p.preferencesUpdate({ locale: 'de' })
    expect(await restore(p, text, 'merge')).toEqual(['locale'])
    expect(await localeOf(p)).toBe('de')
    await restore(p, text, 'replace')
    expect(await localeOf(port(s))).toBe('ru')
    expect(s.map.has(LANGUAGE_KEY)).toBe(false)
  })
})

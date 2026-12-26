// All languages of the list: each has a catalog that is read on demand, texts and counts, a place
// in the detection, the picker and the core.
import { readFileSync } from 'node:fs'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { formatNumber, inLanguage, LANGUAGES, locale, t, tn } from '.'
import { catalogOf } from './catalogs'
import { languageOf } from './languages'

afterEach(() => locale.set('auto'))

const CODES = ['en', 'ru', 'de', 'es', 'pt-BR']
const source = (path: string) => readFileSync(new URL(`../../../../${path}`, import.meta.url), 'utf8')

describe('the list of languages', () => {
  it('has five, named in themselves, and the core knows the same', () => {
    expect(LANGUAGES.map((l) => l.code)).toEqual(CODES)
    expect(LANGUAGES.map((l) => l.name)).toEqual(['English', 'Русский', 'Deutsch', 'Español', 'Português (Brasil)'])
    const listed = /UI_LANGUAGES: \[&str; \d+\] = \[([^\]]*)\]/.exec(source('crates/tutor/src/chat.rs'))![1]
    expect([...listed.matchAll(/"([^"]+)"/g)].map((m) => m[1])).toEqual(CODES)
  })

  it('takes the language of the system by its primary tag, English without one', () => {
    const systems = { 'ru-RU': 'ru', 'RU-ua': 'ru', de: 'de', 'de-AT': 'de', 'es-MX': 'es', 'ES-419': 'es', pt: 'pt-BR', 'pt-PT': 'pt-BR', 'pt-BR': 'pt-BR', 'en-US': 'en' }
    for (const [system, code] of Object.entries(systems)) expect(languageOf(system), system).toBe(code)
    for (const other of ['uk-UA', 'rue', 'fr', 'est', 'den', '-', '', undefined]) expect(languageOf(other), String(other)).toBe('en')
  })

  it('shows English where the content has no other text', () => {
    locale.set('de')
    expect(inLanguage({ en: 'Slope', ru: 'Наклон' })).toBe('Slope')
    expect(inLanguage({ en: 'Slope', de: 'Steigung' })).toBe('Steigung')
  })
})

describe.each(LANGUAGES)('$code', ({ code, tag }) => {
  it('has a catalog of its own, with texts and counts', () => {
    locale.set(code)
    expect([locale.current, locale.tag, locale.loading]).toEqual([code, tag, false])
    const messages = catalogOf(code)
    expect(t('settings.language.label')).toBe(messages['settings.language.label'])
    if (code !== 'en') expect(t('settings.language.label')).not.toBe('Language')
    expect(t('app.pageTitle', { page: 'X' })).toContain('X')
    for (const n of [0, 1, 2, 5, 21, 1.5, 1_000_000]) expect(tn('plan.strip.weeks', n), String(n)).toContain(String(n))
  })

  it('writes the decimal mark of the language', () => {
    locale.set(code)
    expect(formatNumber(0.5)).toBe(code === 'en' ? '0.5' : '0,5')
  })
})

it('counts none as one in Portuguese only, and a million like many', () => {
  const form = (n: number) => (['one', 'other'] as const).find((f) => tn('plan.strip.weeks', n) === t(`plan.strip.weeks.${f}`, { count: n }))
  for (const [code, zero] of [['de', 'other'], ['es', 'other'], ['pt-BR', 'one']] as const) {
    locale.set(code)
    expect([form(0), form(1), form(2), form(1_000_000)], code).toEqual([zero, 'one', 'other', 'other'])
  }
})

describe('reading a catalog', () => {
  async function fresh() {
    vi.resetModules()
    const { locale: store } = await import('./locale.svelte')
    return store
  }
  afterEach(() => vi.resetModules())

  it('keeps the language on screen until the next one is here', async () => {
    const store = await fresh()
    store.set('de')
    expect([store.current, store.loading]).toEqual(['en', true])
    await vi.waitFor(() => expect(store.current).toBe('de'))
    expect(store.loading).toBe(false)
  })

  it('shows the last choice when several are made at once', async () => {
    const store = await fresh()
    for (const code of ['de', 'es', 'pt-BR', 'ru'] as const) store.set(code)
    await vi.waitFor(() => expect(store.current).toBe('ru'))
    await new Promise((done) => setTimeout(done, 20))
    expect(store.current).toBe('ru')
    store.set('es')
    store.set('en')
    await new Promise((done) => setTimeout(done, 20))
    expect(store.current).toBe('en')
  })

  it('stays usable when the file cannot be read, and tries again', async () => {
    vi.resetModules()
    let broken = true
    vi.doMock('./catalogs', async (original) => {
      const real = await original<typeof import('./catalogs')>()
      return { ...real, loadCatalog: async (l: Parameters<typeof real.loadCatalog>[0]) => (broken ? Promise.reject(new Error('offline')) : real.loadCatalog(l)) }
    })
    try {
      const { locale: store } = await import('./locale.svelte')
      store.set('de')
      await vi.waitFor(() => expect(store.loading).toBe(false))
      expect(store.current).toBe('en')
      broken = false
      store.set('de')
      await vi.waitFor(() => expect(store.current).toBe('de'))
    } finally {
      vi.doUnmock('./catalogs')
    }
  })
})

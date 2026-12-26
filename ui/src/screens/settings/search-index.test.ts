import { describe, expect, it } from 'vitest'
import { readFileSync, readdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { SETTINGS, findSettings } from './search-index'
import { matches } from './text-match'

const desk = { web: false, touch: false }
const ids = (query: string, here = desk) => findSettings(query, here).map((s) => s.id)

const HERE = fileURLToPath(new URL('.', import.meta.url))
const markup = readdirSync(HERE, { recursive: true })
  .map(String)
  .filter((f) => f.endsWith('.svelte'))
  .map((f) => readFileSync(HERE + f, 'utf8'))
  .join('\n')

describe('the settings index', () => {
  it('names every setting once', () => {
    expect(new Set(SETTINGS.map((s) => s.id)).size).toBe(SETTINGS.length)
  })

  it('points only at rows the pages mark', () => {
    // `id="x"` on a SettingRow or `data-setting="x"` on anything else.
    const unmarked = SETTINGS.filter((s) => !markup.includes(`id="${s.id}"`) && !markup.includes(`data-setting="${s.id}"`)).map((s) => s.id)
    expect(unmarked).toEqual([])
  })

  it('finds a setting by its name and by a further word, the name first', () => {
    expect(ids('grid')[0]).toBe('grid')
    expect(ids('solo')).toContain('mode')
    expect(ids('sync')[0]).toMatch(/^sync/)
    expect(ids('  THEME ')[0]).toBe('theme')
  })

  it('finds nothing for an empty or unknown query', () => {
    expect(ids('   ')).toEqual([])
    expect(ids('qqqq')).toEqual([])
  })

  it('leaves out what this build or screen does not have', () => {
    expect(ids('sync', { web: true, touch: false })).not.toContain('sync')
    expect(ids('shortcuts', { web: false, touch: true })).not.toContain('shortcuts')
  })
})

describe('matching typed words', () => {
  it('takes every word in any order and case', () => {
    expect(matches('grid GRAPH', 'Graph grid')).toBe(true)
    expect(matches('graph sync', 'Graph grid')).toBe(false)
  })

  it('treats the two forms of the Russian letter ye as one', () => {
    expect(matches('\u0435\u0449\u0435', '\u0415\u0449\u0451', 'ru-RU')).toBe(true)
  })
})

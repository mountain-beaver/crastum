// The older packs and the lab in every language but English: complete, of the same revision, with the same numbers.
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { freshData } from '../data/core.fixture'
import { LANGUAGES, locale } from '../i18n'
import { translated } from './translate'
import type { PackText } from './types'

interface Pack {
  id: string
  rev: number
  tasks: { id: string; scene?: { table?: { caption: string; columns: string[] } }; prompt: string; answer: Answer; misconceptions?: { tag: string }[]; variants?: Version[] }[]
}
type Item = { key: string; text: string }
type Answer = { kind: string; unit?: string; options?: Item[]; items?: Item[] }
type Version = { prompt: string; answer: Answer; misconceptions?: { tag: string }[] }
const NAMES = ['sine', 'slope', 'ohm', 'binary-search', 'harmonic', 'parabola', 'powers-of-two', 'solids']
const packOf = (name: string) => JSON.parse(readFileSync(new URL(`../../../../packs/${name === 'solids' ? 'lab/' : ''}${name}.json`, import.meta.url), 'utf8')) as Pack
/** The texts by language, as translate.ts finds them. */
const FILES = import.meta.glob<Record<string, Readonly<Record<string, PackText>>>>(['./ready.*.ts', '!./ready.test.ts'], { eager: true })
const readyOf = (code: string) => Object.values(FILES[`./ready.${code}.ts`] ?? {})[0] ?? {}
/** What a text for the learner never holds: a long dash, an exclamation mark, the polite address. */
const TONE: Record<string, RegExp> = {
  ru: /—|(?<![а-яё])[Вв](ы(?![а-яё])|аш)|(?<!ба)йте(?![а-яё])|!/,
  de: /—|!|\bIhnen\b|\bIhr(e[mnrs]?)?\b|en Sie\b/,
  es: /—|[!¡]|\b[Uu]sted(es)?\b/,
  'pt-BR': /—|!|\b[Oo] senhor\b|\b[Aa] senhora\b/,
}
const TRANSLATED = LANGUAGES.map((l) => l.code).filter((code) => code !== 'en')
const numbers = (text: string) => (text.replaceAll('−', '-').match(/\d+(?:[.,]\d+)?/g) ?? []).map((n) => n.replace(',', '.')).sort()
/** An option of symbols only (`y = 2x − 1`, `150°`) reads the same in every language. */
const isWords = (text: string) => /[A-Za-z]{2}/.test(text)

it('puts the words of a table over the numbers of the pack', async () => {
  const { port } = await freshData()
  const table = async () => {
    const task = (await translated(port).packList()).find((p) => p.id === 'atlas.slope')!.tasks.find((x) => x.id === 'set-line')!
    return task.scene?.table
  }
  expect((await table())?.caption).toBe('Points on the starting line y = 0')
  locale.set('ru')
  try {
    expect(await table()).toMatchObject({ caption: 'Точки на начальной прямой y = 0', columns: ['x', 'y'], rows: expect.any(Array) })
  } finally {
    locale.set('en')
  }
})

it('reaches the screen in every language and stays English in English', async () => {
  const { port } = await freshData()
  const shown = translated(port)
  const title = async () => (await shown.packList()).find((p) => p.id === 'atlas.slope')?.tasks.find((x) => x.id === 'set-line')?.title
  expect(await title()).toBe('Set a line')
  try {
    for (const code of TRANSLATED) {
      locale.set(code)
      const said = readyOf(code)['atlas.slope']!.tasks['set-line']!.title
      expect(said, code).not.toBe('Set a line')
      expect(await title(), code).toBe(said)
    }
  } finally {
    locale.set('en')
  }
})

it('has a file for every language and no other', () => {
  expect(Object.keys(FILES).sort()).toEqual(TRANSLATED.map((code) => `./ready.${code}.ts`).sort())
  for (const code of TRANSLATED) expect(Object.keys(readyOf(code)).sort(), code).toEqual(NAMES.map((n) => `atlas.${n}`).sort())
})

describe.each(TRANSLATED.flatMap((code) => NAMES.map((name) => ({ code, name }))))('$name in $code', ({ code, name }) => {
  const pack = packOf(name)
  const text = readyOf(code)[pack.id]!

  it('belongs to this revision and has every task once', () => {
    expect(text.rev).toBe(pack.rev)
    expect(Object.keys(text.tasks).sort()).toEqual(pack.tasks.map((x) => x.id).sort())
  })

  it('says every option and repair, with the numbers of the task', () => {
    for (const x of pack.tasks) {
      const all = [x, ...(x.variants ?? [])]
      const said = text.tasks[x.id]!.versions
      expect(said.length, x.id).toBe(all.length)
      all.forEach((y, i) => {
        const v = said[i]!
        const at = `${x.id}#${i}`
        expect(numbers(v.prompt).filter((n) => !['2', '1'].includes(n)), at).toEqual(numbers(y.prompt).filter((n) => !['2', '1'].includes(n)))
        const words = [...(y.answer.options ?? []), ...(y.answer.items ?? [])].filter((o) => isWords(o.text)).map((o) => o.key)
        expect(Object.keys(v.options ?? {}).sort(), at).toEqual(words.sort())
        expect(Object.keys(v.repairs ?? {}).sort(), at).toEqual((y.misconceptions ?? []).map((m) => m.tag).sort())
        expect(!!v.unit, at).toBe(!!y.answer.unit)
      })
    }
  })

  it('names every table of values, column by column', () => {
    for (const x of pack.tasks) {
      const table = x.scene?.table
      const words = text.tasks[x.id]!.versions[0]!.table
      // Its table is gone since revision 2; the words serve the sessions of revision 1.
      if (pack.id === 'atlas.slope' && x.id === 'rise-over-run') {
        expect(words?.columns).toEqual(['x', 'y'])
        continue
      }
      expect(words?.columns.length, x.id).toBe(table?.columns.length)
      if (!table) continue
      expect(words!.caption, x.id).not.toBe(table.caption)
      expect(numbers(words!.caption), x.id).toEqual(numbers(table.caption))
    }
  })

  it('has no long dash, no polite address and no praise', () => {
    expect(JSON.stringify(text)).not.toMatch(TONE[code]!)
  })
})

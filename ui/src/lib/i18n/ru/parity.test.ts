// The Russian catalog must match the English one file for file: the same keys, all four plural
// forms of every counted message, and the same placeholders.
import { describe, expect, it } from 'vitest'

type Messages = Readonly<Record<string, string>>

const load = (modules: Record<string, Record<string, Messages>>): Map<string, Messages> =>
  new Map(
    Object.entries(modules)
      .map(([path, module]) => [path.split('/').pop()!.replace('.ts', ''), module] as const)
      .filter(([name]) => name !== 'index' && !name.endsWith('.test'))
      .map(([name, module]) => [name, Object.assign({}, ...Object.values(module)) as Messages]),
  )

const english = load(import.meta.glob('../en/*.ts', { eager: true }))
const russian = load(import.meta.glob('./!(*.test).ts', { eager: true }))

const FORMS = ['one', 'few', 'many', 'other']
const holes = (text: string): string => [...new Set(text.match(/\{\w+\}/g) ?? [])].sort().join(' ')

/** Each expected Russian key with the English text whose placeholders it must carry. */
function expected(messages: Messages): Map<string, string> {
  const keys = new Map<string, string>()
  for (const [key, text] of Object.entries(messages)) {
    const base = key.replace(/\.(one|other)$/, '')
    const counted = base !== key && `${base}.one` in messages && `${base}.other` in messages
    if (!counted) keys.set(key, text)
    // `one` in Russian is also 21 and 31, so it needs the number even where English says "1".
    else for (const form of FORMS) keys.set(`${base}.${form}`, messages[`${base}.other`]!)
  }
  return keys
}

describe('the Russian catalog', () => {
  it('has the same files as the English one', () => {
    expect([...russian.keys()].sort()).toEqual([...english.keys()].sort())
  })

  for (const [name, messages] of english) {
    const translated = russian.get(name)
    if (!translated) continue
    const want = expected(messages)

    it(`${name}: has the same keys and every plural form`, () => {
      expect(Object.keys(translated).sort()).toEqual([...want.keys()].sort())
    })

    it(`${name}: keeps the placeholders`, () => {
      const wrong = [...want].filter(([key, text]) => key in translated && holes(translated[key]!) !== holes(text))
      expect(wrong.map(([key]) => key)).toEqual([])
    })

    it(`${name}: has no empty text and no em dash`, () => {
      expect(Object.entries(translated).filter(([, text]) => !text.trim() || text.includes('\u2014')).map(([key]) => key)).toEqual([])
    })
  }
})

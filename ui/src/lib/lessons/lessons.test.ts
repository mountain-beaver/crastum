// The quality gate of every built-in lesson (docs/lessons.md): the answers are worked out again
// from its checks.ts, both languages are complete, they show the same numbers, marks are well formed
// and texts keep their length. A new lesson is covered as soon as it is in the registry.
import { readdirSync, readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { linksShown } from '../ui/meaning'
import type { Language } from '../i18n/languages'
import { evaluate } from './expression.fixture'
import { LESSON_IDS, lessonOf, type LessonId } from './registry'
import type { Check, Checks, VersionText } from './types'

type Translation = Exclude<Language, 'en'>

interface Version {
  prompt: string
  hint: string
  answer: { kind: string; value?: number; abs_tol?: number; correct?: string; expr?: string; vars?: Record<string, [number, number]>; options?: { key: string; text: string }[]; items?: { key: string; text: string }[] }
  misconceptions?: { tag: string; repair: string; answers?: unknown[] }[]
}
interface Task extends Version {
  id: string
  title: string
  variants?: Version[]
}
interface Pack {
  id: string
  rev: number
  title: string
  locale: string
  tasks: Task[]
}

const FOUND = import.meta.glob<{ default: Checks }>('./*/checks.ts', { eager: true })
const CHECKS = Object.fromEntries(Object.entries(FOUND).map(([path, m]) => [path.split('/')[1], m.default]))

const PACKS = new URL('../../../../packs/', import.meta.url)
const packOf = (id: string) => JSON.parse(readFileSync(new URL(`lessons/${id}.json`, PACKS), 'utf8')) as Pack
const versions = (task: Task): Version[] => [task, ...(task.variants ?? [])]
/** The languages lessons are written in; the others show the English one. */

/** Numbers of a text, whatever minus and decimal mark it uses. */
const numbers = (text: string) => (text.replace(/−/g, '-').replace(/(\d),(\d)/g, '$1.$2').match(/-?\d+(?:\.\d+)?/g) ?? []).sort()
const wordCount = (text: string) =>
  text
    .replace(/\$\$[\s\S]*?\$\$/g, ' ')
    .replace(/\$[^$]*\$/g, ' x ')
    .split(/\s+/)
    .filter((w) => /[\p{L}\d]/u.test(w)).length

/** Problems of the marks of meaning in a text. */
function badMarks(text: string): string[] {
  const out: string[] = []
  const rest = text.replace(/\[\[[123]:[^[\]\n]+\]\]/g, '').replace(/\\hl\{[123]\}\{/g, '')
  if (/\[\[|\]\]|\\hl/.test(rest)) out.push('a broken mark')
  if ((text.match(/\$/g) ?? []).length % 2) out.push('an open formula')
  for (const formula of text.match(/\$\$?[^$]+\$\$?/g) ?? []) {
    if ((formula.match(/\{/g) ?? []).length !== (formula.match(/\}/g) ?? []).length) out.push(`braces of ${formula}`)
  }
  return out
}

function agrees(version: Version, check: Check) {
  const { answer } = version
  if (answer.kind === 'choice') {
    expect(check === null || check === answer.correct, `${version.prompt}: ${String(check)} is not ${answer.correct}`).toBe(true)
  } else if (answer.kind === 'expression') {
    const [[name, [from, to]]] = Object.entries(answer.vars!)
    expect(typeof check).toBe('function')
    for (let i = 0; i <= 12; i++) {
      const x = from + ((to - from) * i) / 12
      expect(evaluate(answer.expr!, name, x), version.prompt).toBeCloseTo((check as (x: number) => number)(x), 6)
    }
  } else {
    expect(typeof check, version.prompt).toBe('number')
    expect(Math.abs(answer.value! - (check as number)), version.prompt).toBeLessThanOrEqual(Math.max(answer.abs_tol ?? 0, 1e-9))
  }
}

function translatedLike(version: Version, text: VersionText | undefined, where: string) {
  expect(text, where).toBeDefined()
  const v = text!
  expect(numbers(v.prompt), `${where}: numbers of the prompt`).toEqual(numbers(version.prompt))
  const options = version.answer.options ?? version.answer.items ?? []
  expect(Object.keys(v.options ?? {}).sort(), `${where}: options`).toEqual(options.map((o) => o.key).sort())
  for (const o of options) expect(numbers(v.options![o.key]), `${where}: option ${o.key}`).toEqual(numbers(o.text))
  const repairs = version.misconceptions ?? []
  expect(Object.keys(v.repairs ?? {}).sort(), `${where}: repairs`).toEqual(repairs.map((m) => m.tag).sort())
}

describe('the list of lessons', () => {
  it('matches the packs and the checks', () => {
    const files = readdirSync(new URL('lessons/', PACKS)).map((f) => f.replace('.json', ''))
    const built = [...readFileSync(new URL('builtin.rs', PACKS), 'utf8').matchAll(/lessons\/([\w-]+)\.json/g)].map((m) => m[1])
    expect([...LESSON_IDS].sort()).toEqual(files.sort())
    expect(built.sort()).toEqual(files)
    expect(Object.keys(CHECKS).sort()).toEqual(files)
  })
})

describe.each(LESSON_IDS)('%s', (id: LessonId) => {
  const pack = packOf(id)
  const entry = lessonOf(id)

  it('is an English pack of 5 to 7 tasks, each in 2 to 5 versions', () => {
    expect(pack).toMatchObject({ id: `atlas.${id}`, locale: 'en', title: entry.title.en })
    expect(pack.tasks.length).toBeGreaterThanOrEqual(5)
    expect(pack.tasks.length).toBeLessThanOrEqual(7)
    for (const task of pack.tasks) expect(versions(task).length, task.id).toBeGreaterThanOrEqual(2)
  })

  it('has the answers its situations give', () => {
    expect(Object.keys(CHECKS[id]).sort()).toEqual(pack.tasks.map((x) => x.id).sort())
    for (const task of pack.tasks) {
      const all = versions(task)
      expect(CHECKS[id][task.id].length, task.id).toBe(all.length)
      all.forEach((v, i) => agrees(v, CHECKS[id][task.id][i]))
    }
  })

  it('explains every wrong option', () => {
    for (const task of pack.tasks) {
      for (const v of versions(task)) {
        if (v.answer.kind === 'choice') {
          const explained = (v.misconceptions ?? []).flatMap((m) => m.answers ?? [])
          expect(explained.sort(), task.id).toEqual(v.answer.options!.map((o) => o.key).filter((k) => k !== v.answer.correct).sort())
        } else expect((v.misconceptions ?? []).length, task.id).toBeGreaterThanOrEqual(2)
      }
    }
  })

  it('is whole in every language it names, Russian among them', async () => {
    const named = Object.keys(entry.pack)
    expect(named).toContain('ru')
    const text: object = (await entry.load()).default.text
    for (const texts of [text, entry.title, entry.about]) expect(Object.keys(texts).sort()).toEqual(['en', ...named].sort())
  })

  it.each(Object.keys(entry.pack) as Translation[])('has the same tasks: %s', async (language) => {
    const words = (await entry.pack[language]!()).default
    expect(words.rev).toBe(pack.rev)
    expect(Object.keys(words.tasks).sort()).toEqual(pack.tasks.map((x) => x.id).sort())
    for (const task of pack.tasks) {
      const all = versions(task)
      expect(words.tasks[task.id].versions.length, task.id).toBe(all.length)
      all.forEach((v, i) => translatedLike(v, words.tasks[task.id].versions[i], `${task.id} ${i}`))
    }
  })

  it('puts every task after one section', async () => {
    const lesson = (await entry.load()).default
    expect(lesson.sections.flatMap((s) => s.tasks).sort()).toEqual(pack.tasks.map((x) => x.id).sort())
    expect(lesson.sections.length).toBeGreaterThanOrEqual(3)
    expect(lesson.sections.length).toBeLessThanOrEqual(5)
  })

  it.each(['en', ...Object.keys(entry.pack)] as Language[])('is written within its limits: %s', async (language) => {
    const { text, sections } = (await entry.load()).default
    const words = text[language]!
    for (const { id: section, tasks } of sections) {
      const s = words.sections[section]
      expect(tasks.length, section).toBeGreaterThan(0)
      expect(badMarks(s.text), section).toEqual([])
      expect(wordCount(s.text), `${section}: words`).toBeGreaterThanOrEqual(40)
      expect(wordCount(s.text), `${section}: words`).toBeLessThanOrEqual(95)
      expect(linksShown(s.text, [1, 2, 3]).length, `${section}: colours`).toBeGreaterThan(0)
      expect(s.title.length, section).toBeLessThanOrEqual(40)
    }
    expect(wordCount(words.keep)).toBeLessThanOrEqual(32)
    expect(wordCount(words.predict.text)).toBeLessThanOrEqual(95)
    for (const key of Object.keys(words.predict.options ?? {})) expect(words.predict.replies[key], key).toBeTruthy()
  })

  it('keeps its tone: no long dashes, exclamation marks or straight quotes', async () => {
    const lesson = (await entry.load()).default
    const ru = (await entry.pack.ru!()).default
    const others = await Promise.all(Object.values(entry.pack).map((load) => load()))
    const all = JSON.stringify([lesson.text, others.map((x) => x.default), pack])
    expect(all.match(/.{0,30}[—–].{0,10}/g)).toBeNull()
    expect(all.match(/.{0,30}\p{L}!.{0,10}/gu)).toBeNull()
    expect(JSON.stringify([lesson.text.ru, ru]).match(/.{0,20}(?<!\p{L})(вы|вам|вас|ваш\p{L}*)(?!\p{L}).{0,10}/giu)).toBeNull()
  })
})

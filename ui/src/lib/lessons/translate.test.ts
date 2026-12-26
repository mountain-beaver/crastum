// The Russian texts reach every place that shows a task of a lesson: on the real core, with the
// answers graded by it. English stays exactly what the pack says.
import { readFileSync } from 'node:fs'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { createWebPort } from '../bridge/webstore'
import type { TaskView } from '../bridge/wire'
import { core, MemoryStorage } from '../data/core.fixture'
import { locale } from '../i18n'
import { LESSON_IDS, lessonOf } from './registry'
import { translated } from './translate'

const DAY = 86_400_000
const CYRILLIC = /\p{Script=Cyrillic}/u
const pack = 'atlas.gradient-descent'
let t = 0
let events = 0

function open() {
  t = 1_800_000_000_000
  let n = 0
  const plain = createWebPort({ core: core(), storage: new MemoryStorage(), now: () => (t += 1000), token: () => `tok-${++n}` })
  return { plain, port: translated(plain) }
}

async function begin(port: ReturnType<typeof open>['port'], task: string, session = `s-${task}`) {
  await port.threadCreate({ id: 't-1', title: 'x', subject: 'programming', kind: 'lesson', topic: 'gradient-descent' })
  return port.sessionBegin({ thread_id: 't-1', session_id: session, pack_id: pack, pack_rev: 1, task_id: task, mode: 'guided' })
}
const submit = (port: ReturnType<typeof open>['port'], session: string, answer: Parameters<typeof port.attemptSubmit>[0]['answer']) =>
  port.attemptSubmit({ session_id: session, client_event: `ce-${++events}`, answer })

const shown = (v: TaskView) => [v.title, v.prompt, ...(v.input.kind === 'choice' ? v.input.options.map((o) => o.text) : [])]

describe('the texts of lessons in the language on screen', () => {
  beforeEach(() => locale.set('ru'))
  afterEach(() => locale.set('en'))

  it('are Russian in the list of packs, for every built-in pack', async () => {
    const { port } = open()
    const list = await port.packList()
    for (const id of LESSON_IDS) {
      const found = list.find((p) => p.id === `atlas.${id}`)!
      expect(found.title).toBe(lessonOf(id).title.ru)
      for (const task of found.tasks) for (const text of [task.title, task.prompt]) expect(text).toMatch(CYRILLIC)
    }
    for (const p of list) for (const text of [p.title, ...p.tasks.flatMap((x) => [x.title, x.prompt])]) expect(text, p.id).toMatch(CYRILLIC)
  })

  it('are English word for word when the language is English', async () => {
    locale.set('en')
    const { plain, port } = open()
    expect(await port.packList()).toEqual(await plain.packList())
  })

  it('are English where a lesson is not translated, beside the older packs that are', async () => {
    const { plain, port } = open()
    const english = await plain.packList()
    for (const code of ['de', 'es', 'pt-BR'] as const) {
      locale.set(code)
      for (const p of await port.packList()) {
        const source = english.find((x) => x.id === p.id)!
        const id = LESSON_IDS.find((x) => p.id === `atlas.${x}`)
        if (id && !lessonOf(id).pack[code]) expect(p, code).toEqual(source)
        else expect(p.title, `${code} ${p.id}`).not.toBe(source.title)
      }
      const opened = await begin(port, 'step-size', `s-${code}`)
      expect(opened.task.prompt).not.toMatch(CYRILLIC)
    }
  })

  it('are Russian in a session: the task, the repair, the hint and the solution', async () => {
    const { port } = open()
    const opened = await begin(port, 'step-size')
    for (const text of [...shown(opened.task), opened.view.title, opened.view.prompt]) expect(text).toMatch(CYRILLIC)
    const wrong = await submit(port, 's-step-size', { kind: 'choice', key: 'creep' })
    expect(wrong.receipt.correct).toBe(false)
    expect(wrong.receipt.misconception?.repair).toMatch(CYRILLIC)
    const hint = await port.hintRequest({ session_id: 's-step-size', client_event: 'ce-h' })
    expect(hint.content.kind === 'text' && hint.content.text).toMatch(CYRILLIC)
    const again = await port.sessionOpen({ session_id: 's-step-size' })
    expect(again.view.help.map((h) => (h.content.kind === 'text' ? h.content.text : ''))[0]).toMatch(CYRILLIC)
    const thread = await port.threadOpen({ thread_id: 't-1' })
    const receipts = thread.messages.filter((m) => m.attempt_id).map((m) => m.attachment as { misconception: { repair: string } | null })
    expect(receipts[0].misconception?.repair).toMatch(CYRILLIC)
  })

  it('are Russian in the skills of a place, which the web demo keeps on an object of its own', async () => {
    const { port } = open()
    await begin(port, 'one-step')
    await submit(port, 's-one-step', { kind: 'numeric', value: 1.7 })
    const rows = await port.places.skillList({ day_start_utc: t })
    expect(rows.length).toBeGreaterThan(0)
    for (const row of rows) expect(row.title).toMatch(CYRILLIC)
    expect(port.places).toBe(port.places)
  })

  it('are Russian in Review, in the version the core chose', async () => {
    const { plain, port } = open()
    await begin(port, 'one-step')
    await submit(port, 's-one-step', { kind: 'numeric', value: 1.7 })
    await submit(port, 's-one-step', { kind: 'numeric', value: 2.3 })
    t += 2 * DAY
    const [item] = (await port.reviewQueue()).items
    const [english] = (await plain.reviewQueue()).items
    expect(item).toMatchObject({ pack, task: 'one-step', pack_title: 'Градиентный спуск', variant: english.variant })
    expect(item.variant).toBeGreaterThan(0)
    expect(item.task_view.prompt).toMatch(CYRILLIC)
    const numbers = (s: string) => s.replace(/−/g, '-').replace(/(\d),(\d)/g, '$1.$2').match(/-?\d+(\.\d+)?/g)
    expect(numbers(item.task_view.prompt)).toEqual(numbers(english.task_view.prompt))
    const out = await port.reviewAnswer({ pack_id: pack, pack_rev: 1, task_id: 'one-step', kind: item.kind, client_event: 'ce-r', answer: { kind: 'numeric', value: 999 }, variant: item.variant })
    expect(out.receipt.explanation).toMatch(CYRILLIC)
  })

  it('are Russian in a check and in its result', async () => {
    const { port } = open()
    await port.threadCreate({ id: 't-1', title: 'x', subject: 'programming', kind: 'lesson', topic: 'gradient-descent' })
    let status = await port.runStart({ run_id: 'r-1', thread_id: 't-1', kind: 'exam', pack_id: pack, pack_rev: 1 })
    for (let i = 0; i < 12 && status.current; i++) {
      expect(status.current.prompt).toMatch(CYRILLIC)
      const { input } = status.current
      if (input.kind === 'choice') for (const o of input.options) expect(o.text).toMatch(CYRILLIC)
      status = await port.runAnswer({ run_id: 'r-1', answer: input.kind === 'choice' ? { kind: 'choice', key: input.options[0].key } : input.kind === 'integer' ? { kind: 'integer', value: 1 } : { kind: 'numeric', value: 1 } })
    }
    const result = await port.runFinish({ run_id: 'r-1' })
    expect(result.items.length).toBeGreaterThan(0)
    for (const item of result.items) {
      expect(item.prompt).toMatch(CYRILLIC)
      expect(item.explanation).toMatch(CYRILLIC)
    }
  })

  it('are Russian on the map of what the learner knows', async () => {
    const { port } = open()
    const map = await port.knowledgeMap({ pack_id: pack, pack_rev: 1 })
    expect(map.title).toBe('Градиентный спуск')
    for (const node of map.nodes) expect(node.title).toMatch(CYRILLIC)
  })

  it('fall back to English for another revision of the pack', async () => {
    const { plain } = open()
    const newer = { ...plain, packList: async () => (await plain.packList()).map((p) => ({ ...p, rev: 99 })) }
    expect((await translated(newer).packList()).find((p) => p.id === pack)?.title).toBe('Gradient descent')
    expect(readFileSync(new URL('../../../../packs/lessons/gradient-descent.json', import.meta.url), 'utf8')).toContain('"rev": 1')
  })
})

// The web demo's folders, places and goals: stored with the learner's data, kept through a
// restart, a backup and the upgrade of older data. No model and, without the core's binding,
// no computed values.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { localDayStart } from '../format'
import type { GoalDraft } from './places'
import { isPlaced } from '../data/places.svelte'
import { createNativePlaces } from './places-native'
import type { Invoke } from './native'
import { core as realCore, freshData, solveTopic } from '../data/core.fixture'
import { STORE_KEY, createWebPort, type KeyValue } from './webstore'

class Memory implements KeyValue {
  map = new Map<string, string>()
  getItem = (k: string) => this.map.get(k) ?? null
  setItem = (k: string, v: string) => void this.map.set(k, v)
  removeItem = (k: string) => void this.map.delete(k)
}

let file = ''
const open = (storage: KeyValue = new Memory(), extra: object = {}) =>
  createWebPort({ core: { ...realCore(), ...extra }, storage, download: (_name, text) => void (file = text) })
const code = (p: Promise<unknown>) => p.then(() => 'ok', (e: { code: string }) => e.code)

const today = () => localDayStart(new Date())

const draft: GoalDraft = {
  name: 'Lines',
  about: '',
  subject: 'mathematics',
  steps: [
    { id: 'a', title: 'Slope', about: '', minutes: 10, requires: [] },
    { id: 'b', title: 'Intercept', about: '', minutes: 10, requires: ['a'] },
  ],
}

async function withTopic(storage = new Memory()) {
  const port = open(storage)
  await port.threadCreate({ id: 'u-1', subject: 'mine', title: 'Why is the sky blue?', kind: 'own' })
  const folder = await port.places.folderSave({ name: ' Test ', subject: 'physics', test_date: '2027-01-15' })
  return { storage, port, folder }
}

describe('web places', () => {
  it('keeps folders and places through a restart', async () => {
    const { storage, port, folder } = await withTopic()
    await port.places.threadPlace({ thread_id: 'u-1', subject: 'other', folder_id: folder.id })
    const again = open(storage)
    expect(await again.places.folderList()).toEqual([folder])
    // The folder decides the subject.
    expect((await again.threadList())[0]).toMatchObject({ subject: 'physics', folder_id: folder.id })
  })

  it('moves the topics with their folder and keeps them when it is deleted', async () => {
    const { port, folder } = await withTopic()
    await port.places.threadPlace({ thread_id: 'u-1', subject: 'physics', folder_id: folder.id })
    await port.places.folderSave({ id: folder.id, name: 'Exam', subject: 'history', test_date: null })
    expect((await port.threadList())[0].subject).toBe('history')
    await port.places.folderDelete({ id: folder.id })
    expect(await port.places.folderList()).toEqual([])
    expect((await port.threadList())[0]).toMatchObject({ id: 'u-1', subject: 'history', folder_id: null })
  })

  it('places a ready lesson: its skills follow, its name and answers stay', async () => {
    const storage = new Memory()
    let port = open(storage)
    const pack = (await port.packList()).find((p) => p.id === 'atlas.derivative')!
    // The label a lesson of the registry is created with, and one of the seven topics.
    await port.threadCreate({ id: 't-derivative', subject: 'mathematics', title: pack.title, kind: 'lesson', topic: 'derivative' })
    await port.threadCreate({ id: 't-sine', subject: 'math', title: 'Sine', kind: 'lesson', topic: 'sine' })
    const folder = await port.places.folderSave({ name: 'Exam', subject: 'physics', test_date: null })
    const [before] = (await port.threadList()).filter((t) => t.id === 't-derivative')
    expect(isPlaced(before)).toBe(false)
    for (const thread_id of ['t-derivative', 't-sine']) await port.places.threadPlace({ thread_id, subject: 'other', folder_id: folder.id })
    // Stored data is checked at the next start: the placed lessons are still there.
    port = open(storage)
    expect(port.notices).toEqual([])
    const placed = (await port.threadList()).find((t) => t.id === 't-derivative')!
    expect(placed).toEqual({ ...before, subject: 'physics', folder_id: folder.id })
    expect(isPlaced(placed)).toBe(true)
    // Opened again, a lesson is found, not made anew.
    expect((await port.threadOpen({ thread_id: 't-derivative' })).thread.folder_id).toBe(folder.id)
    await port.places.folderDelete({ id: folder.id })
    const after = (await open(storage).threadList()).find((t) => t.id === 't-sine')!
    expect(after).toMatchObject({ subject: 'physics', folder_id: null, title: 'Sine' })
    expect(isPlaced(after)).toBe(true)
  })

  it('gives the skills of a placed lesson its folder, and its subject once the folder is gone', async () => {
    const { port } = await freshData()
    await solveTopic(port, 'sine', 1)
    const at = async () => (await port.places.skillList({ day_start_utc: today() })).map((k) => [k.subject, k.folder_id])
    expect(await at()).toEqual([['mathematics', null]])
    const folder = await port.places.folderSave({ name: 'Exam', subject: 'physics', test_date: null })
    await port.places.threadPlace({ thread_id: 't-sine', subject: 'physics', folder_id: folder.id })
    expect(await at()).toEqual([['physics', folder.id]])
    await port.places.folderDelete({ id: folder.id })
    expect(await at()).toEqual([['physics', null]])
  })

  it('refuses what is not a folder or a place', async () => {
    const { port } = await withTopic()
    const save = (r: object) => code(port.places.folderSave({ name: 'x', subject: 'physics', test_date: null, ...r }))
    expect(await save({ name: '  ' })).toBe('invalid')
    expect(await save({ subject: 'cooking' })).toBe('invalid')
    expect(await save({ test_date: '2027-02-30' })).toBe('invalid')
    expect(await save({ id: 'f-none' })).toBe('not_found')
    expect(await code(port.places.threadPlace({ thread_id: 'u-1', subject: 'physics', folder_id: 'f-none' }))).toBe('not_found')
  })

  it('reads version 3 data with no folder and no goal', async () => {
    const { storage } = await withTopic()
    const old = JSON.parse(storage.map.get(STORE_KEY)!)
    old.version = 3
    delete old.folders
    delete old.goals
    delete old.task_marks
    storage.map.set(STORE_KEY, JSON.stringify(old))
    const port = open(storage)
    expect(port.notices).toEqual([])
    expect((await port.threadList()).map((t) => t.id)).toEqual(['u-1'])
    expect(await port.places.folderList()).toEqual([])
  })

  it('reads version 4 data and writes a version an older build refuses instead of setting aside', async () => {
    const { storage } = await withTopic()
    const old = JSON.parse(storage.map.get(STORE_KEY)!)
    expect(old.version).toBe(6)
    const { task_marks, ...before } = old
    expect(task_marks).toEqual([])
    for (const version of [4, 5]) {
      storage.map.set(STORE_KEY, JSON.stringify({ ...before, version }))
      const port = open(storage)
      expect(port.notices).toEqual([])
      expect((await port.places.folderList()).length).toBe(old.folders.length)
      expect(await port.places.withdrawnList()).toEqual([])
    }
  })

  it('carries folders through a backup', async () => {
    const { port, folder } = await withTopic()
    await port.places.threadPlace({ thread_id: 'u-1', subject: 'physics', folder_id: folder.id })
    await port.threadCreate({ id: 't-sine', subject: 'math', title: 'Sine', kind: 'lesson', topic: 'sine' })
    await port.places.threadPlace({ thread_id: 't-sine', subject: 'physics', folder_id: folder.id })
    await port.backupExport()
    const text = file
    for (const mode of ['replace', 'merge'] as const) {
      const other = open()
      const preview = await other.backupPreview({ text, bytes: text.length })
      await other.backupRestore({ token: preview!.token, mode })
      expect(await other.places.folderList()).toEqual([folder])
      expect((await other.threadList()).map((t) => [t.id, t.folder_id]).sort()).toEqual([['t-sine', folder.id], ['u-1', folder.id]])
    }
    // Opened on the other side already, the lesson stays where it is there, and the preview says so.
    const other = open()
    await other.threadCreate({ id: 't-sine', subject: 'math', title: 'Sine', kind: 'lesson', topic: 'sine' })
    const preview = (await other.backupPreview({ text, bytes: text.length }))!
    expect(preview.conflicts.threads).toEqual(['t-sine'])
    await other.backupRestore({ token: preview.token, mode: 'merge' })
    const here = (await other.threadList()).find((t) => t.id === 't-sine')!
    expect([here.subject, isPlaced(here)]).toEqual(['math', false])
  })

  it('has no model, and computes with the core', async () => {
    const { port } = await withTopic()
    const places = port.places
    expect(places.computed).toBe(true)
    expect(await places.skillList({ day_start_utc: today() })).toEqual([])
    expect(await places.goalDraft({ request_id: 'g', goal: 'x', subject: null, folder_id: null, ui_locale: 'en' })).toEqual({ status: 'failed', code: 'needs_model' })
    expect(await places.topicLabel({ request_id: 'l', thread_id: 'u-1', ui_locale: 'en' })).toEqual({ status: 'skipped', code: 'needs_model' })
  })

  it('stores a goal, its steps and the topic tied to one, and frees it when the topic goes', async () => {
    const { port, folder } = await withTopic()
    const goal = await port.places.goalSave({ draft, folder_id: folder.id })
    expect(goal.steps.map((s) => s.state)).toEqual(['next', 'planned'])
    await port.places.goalStep({ goal_id: goal.id, step_id: 'a', known: true, thread_id: 'u-1' })
    // Saved again, a step keeps what the learner did with it.
    const saved = await port.places.goalSave({ id: goal.id, draft, folder_id: folder.id })
    expect(saved.steps[0]).toMatchObject({ known: true, thread_id: 'u-1' })
    await port.threadDelete({ thread_id: 'u-1' })
    await port.places.folderDelete({ id: folder.id })
    const [left] = await port.places.goalList({ day_start_utc: today() })
    expect(left).toMatchObject({ folder_id: null, steps: [{ thread_id: null }, { thread_id: null }] })
    await port.places.goalDelete({ id: goal.id })
    expect(await port.places.goalList({ day_start_utc: today() })).toEqual([])
    const loop = { ...draft, steps: [{ ...draft.steps[0], requires: ['b'] }, draft.steps[1]] }
    expect(await code(port.places.goalSave({ draft: loop, folder_id: null }))).toBe('invalid')
  })

  it('takes computed values from the core when it has them', async () => {
    const seen: unknown[] = []
    const port = open(new Memory(), { skillList: (req: string) => (seen.push(JSON.parse(req)), JSON.stringify({ ok: [] })) })
    expect(port.places.computed).toBe(true)
    await port.places.skillList({ day_start_utc: 5 })
    expect(seen[0]).toMatchObject({ day_start_utc: 5, reviews: [], sessions: [], threads: [], folders: [] })
  })
})

describe('the web review queue', () => {
  afterEach(() => vi.useRealTimers())

  it('takes the skills of one place early and refuses a folder that is gone', async () => {
    vi.useFakeTimers({ toFake: ['Date'] })
    vi.setSystemTime(new Date(2026, 11, 16, 9))
    const { port } = await freshData()
    await solveTopic(port, 'ohm', 2)
    // Answered today, a skill is not offered again the same day.
    vi.setSystemTime(new Date(2026, 11, 17, 9))
    const physics = { kind: 'subject', subject: 'physics' } as const
    expect((await port.reviewQueue({ scope: physics })).items).toEqual([])
    const early = await port.reviewQueue({ scope: physics, ahead: true })
    expect(early.items.map((i) => i.reason)).toEqual(['ahead', 'ahead'])
    expect((await port.reviewQueue({ scope: { kind: 'subject', subject: 'history' }, ahead: true })).items).toEqual([])
    expect(await code(port.reviewQueue({ scope: { kind: 'folder', folder_id: 'dir-gone' } }))).toBe('not_found')
  })
})

describe('native places', () => {
  it('names one host command per method', async () => {
    const calls: [string, unknown][] = []
    const invoke: Invoke = async <T>(cmd: string, args?: Record<string, unknown>) => (calls.push([cmd, args]), null as T)
    const port = createNativePlaces(invoke)
    await port.folderList()
    await port.folderSave({ name: 'x', subject: 'physics', test_date: null })
    await port.folderDelete({ id: 'f' })
    await port.threadPlace({ thread_id: 't', subject: 'physics', folder_id: null })
    await port.skillList({ day_start_utc: today() })
    await port.goalList({ day_start_utc: today() })
    await port.goalDraft({ request_id: 'g', goal: 'x', subject: null, folder_id: null, ui_locale: 'en' })
    await port.goalDraftCancel({ request_id: 'g' })
    await port.goalSave({ draft, folder_id: null })
    await port.goalStep({ goal_id: 'g', step_id: 'a' })
    await port.goalDelete({ id: 'g' })
    await port.topicLabel({ request_id: 'l', thread_id: 't', ui_locale: 'ru' })
    expect(calls.map((c) => c[0])).toEqual(['folder_list', 'folder_save', 'folder_delete', 'thread_place', 'skill_list', 'goal_list', 'goal_draft', 'goal_draft_cancel', 'goal_save', 'goal_step', 'goal_delete', 'topic_label'])
    expect(calls[0][1]).toBeUndefined()
    expect(calls[2][1]).toEqual({ request: { id: 'f' } })
  })
})

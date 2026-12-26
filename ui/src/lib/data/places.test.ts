import { describe, expect, it, vi } from 'vitest'
import type { Folder, SkillRow } from '../bridge/places'
import type { ThreadSummary } from '../bridge/wire'
import { daysLeft, deferredDelete, groupTopics, isPlaced, placeOfThread, threadName } from './places.svelte'
import { parseRoute } from '../router/routes'

const folder: Folder = { id: 'a', name: 'Test', created_utc: 1, subject: 'physics', test_date: null }
const topic: ThreadSummary = { id: 't', kind: 'own', subject: 'mine', topic: null, archived: false, pinned: false,
  chat_mode: 'explain', created_utc: 1, updated_utc: 2, title: 'Title' }
const skill: SkillRow = { pack_id: 'p', task_id: 'a', title: 'Question', due: true, ready: true, firm: 1,
  thread_id: null, folder_id: null, subject: 'physics', due_utc: 1 }

describe('places', () => {
  it('uses the folder subject and counts due skills, including cards without a thread', () => {
    const groups = groupTopics([{ ...topic, folder_id: 'a' }, { ...topic, id: 'b', folder_id: 'gone' }],
      [folder], [skill, { ...skill, due: false }], true)
    expect(groups.map((g) => [g.subject, g.due])).toEqual([['physics', 1], ['other', 0]])
    expect(groups[0].folders[0].topics[0].id).toBe('t')
    expect(groups[1].topics[0].id).toBe('b')
  })
  it('keeps only own visible topics, pinned then recent, under Other without a port', () => {
    const groups = groupTopics([topic, { ...topic, id: 'b', updated_utc: 3, subject: 'history' },
      { ...topic, id: 'c', pinned: true }, { ...topic, archived: true }, { ...topic, kind: 'lesson' }], [folder], [skill], false)
    expect(groups.map((g) => g.subject)).toEqual(['other'])
    expect(groups[0].due).toBe(0)
    expect(groups[0].folders).toEqual([])
    expect(groups[0].topics.map((th) => th.id)).toEqual(['c', 'b', 't'])
  })
  it('lists a ready lesson only where it was placed', () => {
    const lesson: ThreadSummary = { ...topic, id: 't-derivative', kind: 'lesson', topic: 'derivative', subject: 'mathematics', title: 'Stored name' }
    // The web store: the field is there once a place was chosen. The app: `placed`.
    const web = [lesson, { ...lesson, id: 't-w', folder_id: null }, { ...lesson, id: 't-f', folder_id: 'a' }]
    const app = [{ ...lesson, folder_id: null, placed: false }, { ...lesson, id: 't-w', folder_id: null, placed: true }, { ...lesson, id: 't-f', folder_id: 'a', placed: true }]
    for (const threads of [web, app]) {
      expect(threads.map(isPlaced)).toEqual([false, true, true])
      const groups = groupTopics(threads, [folder], [], true)
      expect(groups.map((g) => [g.subject, g.topics.map((th) => th.id), g.folders.flatMap((f) => f.topics.map((th) => th.id))]))
        .toEqual([['mathematics', ['t-w'], []], ['physics', [], ['t-f']]])
      // Unplaced, it can go under its own subject; placed, not where it is.
      expect(placeOfThread(threads[0])).toBeUndefined()
      expect(placeOfThread(threads[1])).toBe(threads[1])
      expect(groupTopics(threads, [folder], [], false)).toEqual([])
    }
    expect(threadName(lesson)).toBe('The derivative as slope')
    expect(threadName({ ...lesson, id: 't-ohm', topic: 'ohm' })).toBe('Ohm’s law')
    expect(threadName(topic)).toBe('Title')
  })
  it('counts calendar days even late in the day', () => {
    expect(daysLeft('2026-03-30', new Date(2026, 2, 29, 23).getTime())).toBe(1)
    expect(daysLeft(null, 0)).toBeNull()
  })
  it('undo prevents a later deletion and failed deletion restores once', async () => {
    const remove = vi.fn(async () => false)
    const restore = vi.fn(async () => {})
    const finish = deferredDelete(remove, restore)
    await finish(true)
    await finish(false)
    expect(remove).not.toHaveBeenCalled()
    await deferredDelete(remove, restore)(false)
    expect(restore).toHaveBeenCalledTimes(2)
  })
  it('commits deletion once when the undo window ends', async () => {
    const remove = vi.fn(async () => true)
    const restore = vi.fn(async () => {})
    const finish = deferredDelete(remove, restore)
    await finish(false)
    await finish(true)
    expect(remove).toHaveBeenCalledOnce()
    expect(restore).not.toHaveBeenCalled()
  })
  it('accepts known subjects and folder ids', () => {
    expect(parseRoute('folder/abc-2')).toEqual({ area: 'folder', tab: 'abc-2' })
    expect(parseRoute('subject/physics')?.tab).toBe('physics')
    expect(parseRoute('subject/mine')).toBeNull()
  })
})

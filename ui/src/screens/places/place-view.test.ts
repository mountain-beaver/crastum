import { describe, expect, it } from 'vitest'
import type { Folder, SkillRow, WithdrawnTask } from '../../lib/bridge/places'
import type { ThreadSummary } from '../../lib/bridge/wire'
import { groupTopics } from '../../lib/data/places.svelte'
import { reviewTab, scopeOf } from '../../lib/router/review-route'
import { parseRoute } from '../../lib/router/routes'
import { placeOf, placeOfPack, withdrawnForPlace } from './place-view'

const folder: Folder = { id: 'f1', name: 'Exam', subject: 'physics', test_date: '2027-01-01', created_utc: 1 }
const topic = (id: string, folder_id: string | null): ThreadSummary => ({
  id, folder_id, kind: 'own', subject: 'physics', topic: null, title: id, archived: false, pinned: false, chat_mode: 'explain', created_utc: 1, updated_utc: 1,
})
const skill = (task_id: string, patch: Partial<SkillRow>): SkillRow => ({
  pack_id: 'p', task_id, title: task_id, thread_id: null, subject: 'physics', folder_id: null, due_utc: 5, due: false, ready: true, firm: 1, ...patch,
})
const skills = [skill('held', { firm: 4 }), skill('due', { due: true, folder_id: 'f1' }), skill('else', { subject: 'history' })]
const groups = groupTopics([topic('a', null), topic('b', 'f1')], [folder], skills, true)

describe('place pages', () => {
  it('shows a subject with its folders, loose topics and skills', () => {
    const place = placeOf('subject', 'physics', groups, [folder], skills)!
    expect(place).toMatchObject({ folder: null, topicCount: 2, due: 1, held: 1 })
    expect(place.folders.map((f) => [f.folder.id, f.topics.map((t) => t.id)])).toEqual([['f1', ['b']]])
    expect(place.topics.map((t) => t.id)).toEqual(['a'])
    expect(place.skills.map((s) => s.task_id)).toEqual(['due', 'held'])
  })

  it('shows a folder with its own topics and skills only', () => {
    const place = placeOf('folder', 'f1', groups, [folder], skills)!
    expect(place).toMatchObject({ subject: 'physics', topicCount: 1, due: 1, held: 0, folders: [] })
  })

  it('has an empty page for a subject with nothing and none for a folder that is gone', () => {
    expect(placeOf('subject', 'biology', groups, [folder], skills)).toMatchObject({ topicCount: 0, skills: [] })
    expect(placeOf('folder', 'gone', groups, [folder], skills)).toBeNull()
  })

  it('names a scoped review in the route', () => {
    for (const scope of [{ kind: 'subject', subject: 'mathematics' }, { kind: 'folder', folder_id: 'dir-1' }] as const) {
      const path = `review/${reviewTab(scope)}`
      expect(parseRoute(path)).toEqual({ area: 'review', tab: reviewTab(scope) })
      expect(scopeOf(reviewTab(scope))).toEqual(scope)
    }
    expect(parseRoute('review')).toBeNull()
    expect(parseRoute('review/cooking')).toBeNull()
    expect(parseRoute('review/f-')).toBeNull()
  })

  it('maps withdrawn packs to places by skills, built-in topics/lessons, or generated pack views, and keeps unknown packs reachable everywhere', () => {
    const withdrawn = (pack_id: string, task_id: string): WithdrawnTask => ({
      pack_id, task_id, title: task_id, prompt: 'p', reason: 'unclear', withdrawn_utc: 1,
    })
    const ohmThread: ThreadSummary = { ...topic('t-ohm', 'f1'), kind: 'lesson', topic: 'ohm', subject: 'physics' }
    const ownGenThread: ThreadSummary = { ...topic('u-gen', null), subject: 'history' }
    const threads = [ohmThread, ownGenThread]
    const packOfThread = (id: string) => (id === 'u-gen' ? 'gen.rome' : undefined)

    expect(placeOfPack('p', threads, skills, packOfThread)).toEqual({ subject: 'physics', folder_id: null })
    expect(placeOfPack('atlas.ohm', threads, [], packOfThread)).toEqual({ subject: 'physics', folder_id: 'f1' })
    expect(placeOfPack('atlas.derivative', [], [], packOfThread)).toEqual({ subject: 'mathematics', folder_id: null })
    expect(placeOfPack('gen.rome', threads, [], packOfThread)).toEqual({ subject: 'history', folder_id: null })
    expect(placeOfPack('gen.orphan', threads, [], packOfThread)).toBeNull()

    const list = [
      withdrawn('atlas.ohm', 't1'),
      withdrawn('gen.rome', 't2'),
      withdrawn('gen.orphan', 't3'),
    ]
    // Physics subject sees its folder's task + unknown-place task.
    expect(withdrawnForPlace(list, { subject: 'physics', folder: null }, threads, [], packOfThread).map((t) => t.task_id))
      .toEqual(['t1', 't3'])
    // Folder f1 sees only its folder's task + unknown-place task.
    expect(withdrawnForPlace(list, { subject: 'physics', folder }, threads, [], packOfThread).map((t) => t.task_id))
      .toEqual(['t1', 't3'])
    // Unrelated subject sees only the unknown-place task so it is never unreachable.
    expect(withdrawnForPlace(list, { subject: 'biology', folder: null }, threads, [], packOfThread).map((t) => t.task_id))
      .toEqual(['t3'])
  })
})

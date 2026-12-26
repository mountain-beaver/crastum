// What a subject page or a folder page shows, from the grouped topics and the skill rows.
import { SUBJECTS, type Folder, type SkillRow, type Subject, type WithdrawnTask } from '../../lib/bridge/places'
import type { ThreadSummary } from '../../lib/bridge/wire'
import { threadIdOf } from '../../lib/data/ids'
import type { groupTopics } from '../../lib/data/places.svelte'
import { isLesson, lessonOf } from '../../lib/lessons/registry'
import { stripMarks } from '../../lib/ui/meaning'

export interface Place {
  subject: Subject
  folder: Folder | null
  /** Folders of a subject with their topics; none on a folder page. */
  folders: { folder: Folder; topics: ThreadSummary[] }[]
  /** Topics listed on the page: a subject's without a folder, a folder's own. */
  topics: ThreadSummary[]
  topicCount: number
  skills: SkillRow[]
  due: number
  /** Skills that hold: firmness 3 or more. */
  held: number
}

export const HOLDS = 3

export function placeOf(area: string, tab: string | null, groups: ReturnType<typeof groupTopics>, folders: readonly Folder[], skills: readonly SkillRow[]): Place | null {
  const folder = area === 'folder' ? (folders.find((f) => f.id === tab) ?? null) : null
  const subject = folder ? folder.subject : area === 'subject' ? SUBJECTS.find((s) => s === tab) : undefined
  if (!subject) return null
  const group = groups.find((g) => g.subject === subject)
  const inFolder = folder ? (group?.folders.find((f) => f.folder.id === folder.id)?.topics ?? []) : null
  const own = skills.filter((s) => (folder ? s.folder_id === folder.id : s.subject === subject))
  const cards = folder ? [] : folders.filter((f) => f.subject === subject).map((f) => ({ folder: f, topics: group?.folders.find((x) => x.folder.id === f.id)?.topics ?? [] }))
  const topics = inFolder ?? group?.topics ?? []
  return {
    subject,
    folder,
    folders: cards,
    topics,
    topicCount: topics.length + cards.reduce((n, c) => n + c.topics.length, 0),
    // Due first, then by the day each comes back.
    skills: [...own].sort((a, b) => Number(b.due) - Number(a.due) || a.due_utc - b.due_utc),
    due: own.filter((s) => s.due).length,
    held: own.filter((s) => s.firm >= HOLDS).length,
  }
}

type Summary = ThreadSummary & { folder_id?: string | null }
export interface PackPlace {
  subject: Subject
  folder_id: string | null
}

const subjectOf = (s: string | null | undefined): Subject => (SUBJECTS.includes(s as Subject) ? (s as Subject) : 'other')

/**
 * Finds the subject and folder of a pack from what the page knows: active skills, built-in
 * topic/lesson threads, or a generated lesson linked from a thread's view. Returns null when
 * the place is unknown (e.g. a deleted or unloaded own topic's pack).
 */
export function placeOfPack(
  packId: string,
  threads: readonly Summary[],
  skills: readonly SkillRow[],
  packOfThread?: (threadId: string) => string | undefined,
): PackPlace | null {
  const fromSkill = skills.find((s) => s.pack_id === packId)
  if (fromSkill) return { subject: fromSkill.subject, folder_id: fromSkill.folder_id }
  if (packId.startsWith('atlas.')) {
    const slug = packId.slice(6)
    const th = threads.find((x) => x.id === threadIdOf(slug) || x.topic === slug)
    if (th) return { subject: subjectOf(th.subject), folder_id: th.folder_id ?? null }
    if (isLesson(slug)) return { subject: lessonOf(slug).subject, folder_id: null }
  }
  if (packOfThread) {
    const th = threads.find((x) => packOfThread(x.id) === packId)
    if (th) return { subject: subjectOf(th.subject), folder_id: th.folder_id ?? null }
  }
  return null
}

/** Withdrawn tasks belonging to a place, plus any whose place is unknown so none are unreachable. */
export function withdrawnForPlace(
  withdrawn: readonly WithdrawnTask[],
  place: { subject: Subject; folder: Folder | null },
  threads: readonly Summary[],
  skills: readonly SkillRow[],
  packOfThread?: (threadId: string) => string | undefined,
): WithdrawnTask[] {
  return withdrawn.filter((task) => {
    const known = placeOfPack(task.pack_id, threads, skills, packOfThread)
    if (!known) return true
    return place.folder ? known.folder_id === place.folder.id : known.subject === place.subject
  })
}

export type SkillsFilter = 'all' | 'shaky'

/** Resets the skills filter to "all" when the place changes or nothing is shaky any more. */
export function nextSkillsFilter(current: SkillsFilter, hasShaky: boolean, placeChanged: boolean): SkillsFilter {
  return !hasShaky || placeChanged ? 'all' : current
}

/** One-line plain prompt for a withdrawn task row. */
export const shortPrompt = (text: string) => stripMarks(text).replace(/\s+/g, ' ').trim()

/** Moves focus after restoring a withdrawn task: next row's button, else summary, else page heading. */
export function focusAfterRestore(list: HTMLElement | undefined, summary: HTMLElement | undefined, index: number) {
  const next = list?.querySelectorAll<HTMLButtonElement>('[data-testid="withdrawn-restore"]')[index]
  if (next?.isConnected) next.focus({ preventScroll: true })
  else if (summary?.isConnected) summary.focus({ preventScroll: true })
  else document.querySelector<HTMLElement>('#main h1[data-page-heading], h1[data-page-heading]')?.focus({ preventScroll: true })
}

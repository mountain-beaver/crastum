// Where the ready lessons stand in the app: by subject in the sidebar and on Start, and by the
// title typed there. Everything comes from the registry, so a new entry appears on its own.
import { SUBJECTS, type Subject } from '../bridge/places'
import type { SubjectId } from '../demo/types'
import { LESSON_IDS, lessonOf, type LessonId } from './registry'

/** The subjects of the built-in topics, as the places of a lesson name them. */
export const CATALOGUE: Readonly<Record<Exclude<SubjectId, 'mine'>, Subject>> = {
  math: 'mathematics',
  physics: 'physics',
  cs: 'computing',
}

export const lessonsIn = (subject: Subject): LessonId[] => LESSON_IDS.filter((id) => lessonOf(id).subject === subject)

/** Subjects with a lesson but no built-in topics: they get a group of their own. */
export function extraSubjects(): Subject[] {
  const known = Object.values(CATALOGUE)
  return SUBJECTS.filter((s) => !known.includes(s) && lessonsIn(s).length > 0)
}

const plain = (s: string) => s.trim().replace(/\s+/g, ' ').toLowerCase().replaceAll('ё', 'е')

/** The lesson whose title, in any language, is exactly what was typed. */
export function lessonByTitle(text: string): LessonId | null {
  const typed = plain(text)
  return LESSON_IDS.find((id) => Object.values(lessonOf(id).title).some((title) => plain(title) === typed)) ?? null
}

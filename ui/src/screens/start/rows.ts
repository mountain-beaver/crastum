// What the list on Start holds (D-127): the learner's own rows, the ready topics and lessons of a
// subject, and which picture the stage shows for each.
import { content } from '../../lib/bridge/content'
import type { Subject } from '../../lib/bridge/places'
import type { TopicId } from '../../lib/demo'
import type { IconName } from '../../lib/icons/icons'
import { inLanguage, t, tn } from '../../lib/i18n'
import { CATALOGUE, extraSubjects, lessonsIn } from '../../lib/lessons/listing'
import { LESSON_IDS, lessonOf, lessonOfThread, type LessonId } from '../../lib/lessons/registry'
import { PLACE_ICON } from '../../shell/place-icons'
import type { ModelId } from '../lab/strip'
import { topicText } from '../lab/topic-text'
import { duration } from '../practice/schedule'
import { SUBJECT_ICON, isSolved, type Resume } from './model'
import { fitting, threadSubject, type planStep } from './next'

/** A model has a live drawing; anything else is composed from the icon of its subject. */
export type Picture = { model: ModelId; place: Subject } | { mark: IconName; place: Subject }

export const pictureKey = (p: Picture): string => ('model' in p ? p.model : `mark-${p.place}`)

/** The picture of a built-in topic, the solids model or a lesson; a topic of one's own has none. */
export function pictureOf(id: string): Picture | null {
  if (id === 'solids') return { model: 'solids', place: CATALOGUE.math }
  const topic = content.topic(id)
  if (topic && topic.subject !== 'mine') return { model: topic.id, place: CATALOGUE[topic.subject] }
  if (!(LESSON_IDS as readonly string[]).includes(id)) return null
  const place = lessonOf(id as LessonId).subject
  return { mark: PLACE_ICON[place], place }
}

export function pictureOfThread(threadId: string): Picture | null {
  return pictureOf(lessonOfThread(threadId) ?? content.thread(threadId)?.topic ?? '')
}

interface Ready {
  title: string
  about: string
  solved: boolean
  picture: Picture
}

export type ReadyRow = Ready &
  ({ kind: 'topic'; id: TopicId } | { kind: 'solids'; id: 'solids' } | { kind: 'lesson'; id: LessonId })

export interface Group {
  place: Subject
  name: string
  icon: IconName
  rows: readonly ReadyRow[]
}

/** How many ready rows a subject shows. */
export const READY_ROWS = 5

function topicRow(id: TopicId | 'solids'): ReadyRow {
  const copy = topicText(id)
  const shared = { title: copy.title, about: copy.description, picture: pictureOf(id)! }
  return id === 'solids' ? { ...shared, kind: 'solids', id, solved: false } : { ...shared, kind: 'topic', id, solved: isSolved(id) }
}

function lessonRow(id: LessonId): ReadyRow {
  const lesson = lessonOf(id)
  return { kind: 'lesson', id, title: inLanguage(lesson.title), about: inLanguage(lesson.about), solved: isSolved(id), picture: pictureOf(id)! }
}

/** The subjects with something ready, each with its rows. `next`: the topic the plan gives next, always listed. */
export function readyGroups(next?: string): Group[] {
  const builtin = (['math', 'physics', 'cs'] as const).map((subject) => {
    const ids: (TopicId | 'solids')[] = content.topics().filter((tp) => tp.subject === subject).map((tp) => tp.id)
    if (subject === 'math') ids.push('solids')
    return { place: CATALOGUE[subject], name: t(`shell.subject.${subject}`), icon: SUBJECT_ICON[subject], ids }
  })
  // A ready lesson of a subject without built-in topics brings a group of its own.
  const extra = extraSubjects().map((place) => ({ place, name: t(`shell.place.${place}`), icon: PLACE_ICON[place], ids: [] }))
  return [...builtin, ...extra].map(({ ids, ...group }) => ({
    ...group,
    rows: fitting([...ids.map(topicRow), ...lessonsIn(group.place).map(lessonRow)], next, READY_ROWS),
  }))
}

export interface OwnRow {
  kind: 'review' | 'next' | 'resume'
  icon: IconName
  place: Subject
  title: string
  /** Second line, its parts joined by a dot. */
  detail: string
  /** Relative time of the last activity, after the detail. */
  when?: { text: string; datetime: string }
  /** Subjects with something due (review). */
  subjects?: readonly Subject[]
  picture: Picture | null
  open: () => void
}

export interface Own {
  due: number
  dueSubjects: readonly Subject[]
  planned: ReturnType<typeof planStep>
  resume: Resume | null
  openReview: () => void
  openPlanned: () => void
}

function nextRow(planned: NonNullable<Own['planned']>, open: () => void): OwnRow {
  const { step, own, goal } = planned
  const picture = step.thread_id ? pictureOfThread(step.thread_id) : pictureOf(step.id)
  return {
    kind: 'next',
    icon: 'chart-spline',
    place: own ? goal.subject : (picture?.place ?? threadSubject(step.thread_id ?? `t-${step.id}`)),
    title: step.title,
    detail: [t('lesson.start.next'), ...(own ? [t('practice.pick.minutes', { n: step.minutes })] : [])].join(' · '),
    picture,
    open,
  }
}

/** The learner's own rows in their order: review, the next step, the last topic. */
export function ownRows({ due, dueSubjects, planned, resume, openReview, openPlanned }: Own): OwnRow[] {
  const rows: OwnRow[] = []
  if (due) {
    rows.push({
      kind: 'review',
      icon: 'history',
      place: 'computing',
      title: t('practice.title'),
      detail: [tn('practice.pick.count', due), duration(due)].join(' · '),
      subjects: dueSubjects,
      picture: null,
      open: openReview,
    })
  }
  if (planned) rows.push(nextRow(planned, openPlanned))
  if (resume) {
    rows.push({
      kind: 'resume',
      icon: 'arrow-right',
      place: threadSubject(resume.thread.id),
      title: resume.title,
      detail: [t('lesson.start.resumeShort'), resume.state].join(' · '),
      when: resume.when ? { text: resume.when, datetime: resume.datetime } : undefined,
      picture: pictureOfThread(resume.thread.id),
      open: resume.open,
    })
  }
  return rows
}

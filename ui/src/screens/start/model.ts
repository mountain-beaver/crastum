// What the start screen shows (D-67, D-69): the built-in lessons by subject and the thread to resume.
import { content } from '../../lib/bridge/content'
import { data, threadIdOf } from '../../lib/data/app.svelte'
import type { SubjectId, Thread, TopicId } from '../../lib/demo'
import { isLesson, LESSON_IDS, lessonOf, lessonOfThread, type LessonId } from '../../lib/lessons/registry'
import { router } from '../../lib/router/router.svelte'
import { relativeTime } from '../../lib/format'
import { inLanguage, t } from '../../lib/i18n'
import type { IconName } from '../../lib/icons/icons'

export const SUBJECT_ICON: Record<SubjectId, IconName> = {
  math: 'sigma',
  physics: 'orbit',
  cs: 'code-xml',
  mine: 'pencil-line',
}

export function threadOf(topic: TopicId): Thread | undefined {
  // The plan's next step may be a lesson: its thread opens as its page (`router.openThread`).
  if (isLesson(topic)) return { id: threadIdOf(topic), topic, updatedUtc: data.threadSummary(threadIdOf(topic))?.updated_utc ?? null }
  return content.threads().find((th) => th.topic === topic)
}

/** Every task of the topic is solved (by the core's receipts). */
export function isSolved(topic: TopicId | LessonId): boolean {
  const ev = content.topicEvidence(topic as TopicId)
  return ev.stepsTotal > 0 && ev.stepsDone >= ev.stepsTotal
}

interface Recent {
  id: string
  updatedUtc: number | null
}

export interface Resume {
  thread: Recent
  title: string
  /** "now", "32m", "Yesterday". */
  when: string
  datetime: string
  /** Where the learner stands in the lesson: solved, tried, open, or a topic of their own. */
  state: string
  open: () => void
}

/** Every thread the learner can go back to: their own, the built-in topics and the ready lessons. */
export function resumable(): Recent[] {
  const lessons = LESSON_IDS.map((id) => ({ id: threadIdOf(id), updatedUtc: data.threadSummary(threadIdOf(id))?.updated_utc ?? null }))
  return [...content.learnerThreads(), ...content.threads(), ...lessons]
}

/** The topic with the latest activity, or undefined before the first one. */
export function lastThread(): Recent | undefined {
  return resumable()
    .filter((th) => th.updatedUtc !== null)
    .reduce<Recent | undefined>((last, th) => (last && last.updatedUtc! >= th.updatedUtc! ? last : th), undefined)
}

/** How far the tasks of a built-in topic or lesson are. */
function stateOf(topic: TopicId | LessonId): string {
  const tries = content.topicEvidence(topic as TopicId).attempts
  if (isSolved(topic)) return t('lesson.start.state.solved')
  if (tries === 1) return t('lesson.start.state.try')
  return tries > 1 ? t('lesson.start.state.tries', { n: tries }) : t('lesson.start.state.open')
}

/** A thread as the resume line shows it. */
export function resumeOf(threadId: string): Resume | null {
  const lesson = lessonOfThread(threadId)
  const talk = lesson ? undefined : content.thread(threadId)
  const thread = talk ?? resumable().find((th) => th.id === threadId)
  if (!thread) return null
  const topic = lesson ?? talk?.topic
  const at = thread.updatedUtc === null ? null : new Date(thread.updatedUtc)
  return {
    thread,
    title: lesson ? inLanguage(lessonOf(lesson).title) : content.threadTitle(talk!),
    open: () => router.openThread(thread.id),
    when: at ? relativeTime(at, content.now()) : '',
    datetime: at ? at.toISOString() : '',
    state: topic ? stateOf(topic) : t('lesson.start.state.own'),
  }
}

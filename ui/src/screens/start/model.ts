// What the start screen shows (D-67, D-69): the built-in lessons by subject and the thread to resume.
import { content } from '../../lib/bridge/content'
import type { AnyThread, Subject, SubjectId, Thread, Topic, TopicId } from '../../lib/demo'
import { router } from '../../lib/router/router.svelte'
import { relativeTime } from '../../lib/format'
import { t } from '../../lib/i18n'
import type { IconName } from '../../lib/icons/icons'

export const SUBJECT_ICON: Record<SubjectId, IconName> = {
  math: 'sigma',
  physics: 'orbit',
  cs: 'code-xml',
  mine: 'pencil-line',
}

export function threadOf(topic: TopicId): Thread | undefined {
  return content.threads().find((th) => th.topic === topic)
}

/** Every task of the topic is solved (by the core's receipts). */
export function isSolved(topic: TopicId): boolean {
  const ev = content.topicEvidence(topic)
  return ev.stepsTotal > 0 && ev.stepsDone >= ev.stepsTotal
}

export interface Resume {
  thread: AnyThread
  /** The built-in topic, or null for one of the learner's own topics. */
  topic: Topic | null
  title: string
  subject: Subject
  /** "now", "32m", "Yesterday". */
  when: string
  datetime: string
  /** Where the learner stands in the lesson: solved, tried, open, or a topic of their own. */
  state: string
  open: () => void
}

/** The topic with the latest activity, or undefined before the first one. */
export function lastThread(): AnyThread | undefined {
  return [...content.learnerThreads(), ...content.threads()]
    .filter((th) => th.updatedUtc !== null)
    .reduce<AnyThread | undefined>((last, th) => (last && last.updatedUtc! >= th.updatedUtc! ? last : th), undefined)
}

/** A thread as the resume line shows it. */
export function resumeOf(threadId: string): Resume | null {
  const thread = content.thread(threadId)
  if (!thread) return null
  const topic = content.topic(thread.topic) ?? null
  const now = content.now()
  const at = thread.updatedUtc === null ? null : new Date(thread.updatedUtc)
  const tries = topic ? content.topicEvidence(topic.id).attempts : 0
  const state = !topic
    ? t('lesson.start.state.own')
    : isSolved(topic.id)
    ? t('lesson.start.state.solved')
    : tries === 1
      ? t('lesson.start.state.try')
      : tries > 1
        ? t('lesson.start.state.tries', { n: tries })
        : t('lesson.start.state.open')
  return {
    thread,
    topic,
    title: content.threadTitle(thread),
    open: () => router.openThread(thread.id),
    subject: content.threadSubject(thread),
    when: at ? relativeTime(at, now) : '',
    datetime: at ? at.toISOString() : '',
    state,
  }
}

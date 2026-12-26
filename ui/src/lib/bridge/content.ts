// What screens read about topics, threads and evidence. Two parts, one interface:
//   - presentation of the built-in topics (titles, the conversation opening, the explorer
//     scene, plan tracks, the lab, skills) bundled with the UI (lib/demo);
//   - everything the learner did (threads, own topics, receipts, evidence), read from the
//     content port through `data` (lib/data/app.svelte.ts): the native store or the web demo.
// Tasks and answers come from the packs through atlas-core; this file never grades.
import * as demo from '../demo'
import { sceneLesson } from '../data/scene-words'
import { data } from '../data/app.svelte'
import { topicTitle } from '../data/topic-title'
import { newTopicId, threadIdOf, type BuiltinTopic } from '../data/ids'
import { pendingInitialPrompt, type InitialPrompt } from '../data/initial-prompt.svelte'
import { t } from '../i18n'
import type {
  AnyThread,
  LabContent,
  LearnerThread,
  Plan,
  SceneState,
  Skill,
  Subject,
  SubjectId,
  Thread,
  Topic,
  TopicEvidence,
  PlanId, TopicId,
  TopicLesson,
} from '../demo'

export interface ContentSource {
  /** Clock used for relative times ("32m", "Yesterday"); ticks every minute. */
  now(): Date
  /** Catalogue subjects (the learner's own topics are not one of them). */
  subjects(): readonly Subject[]
  subject(id: SubjectId): Subject
  topics(): readonly Topic[]
  topic(id: string | null): Topic | undefined
  /** Explorer scene of a topic (lesson screen). */
  lesson(id: TopicId): TopicLesson
  /** A topic's explorer at one slider value (and the second parameter, where there is one). */
  sceneState(id: TopicId, value: number, shift?: number): SceneState
  /** Threads of the built-in topics, in catalogue order. */
  threads(): readonly Thread[]
  /** Any thread: a built-in topic's or one of the learner's own topics. */
  thread(id: string): AnyThread | undefined
  /** The learner's own topics: pinned first, then by last activity (D-105). Reactive. */
  learnerThreads(): readonly LearnerThread[]
  /**
   * Starts a topic of the learner's own from their question (D-105): shown at once, stored in
   * the background, with the question waiting in it (`pendingInitialPrompt`). Null for no words.
   */
  startTopic(prompt: InitialPrompt): Promise<LearnerThread | null>
  /** The same without waiting: the topic is there at once, `saved` says whether it was stored. */
  startTopicNow(prompt: InitialPrompt): { id: string; saved: Promise<boolean> } | null
  /** Title of any thread: its topic's title or the learner's words. */
  threadTitle(th: AnyThread): string
  /** Subject of any thread; the learner's own topics share the group "My topics". */
  threadSubject(th: AnyThread): Subject
  /** Groups for navigation: the learner's topics (when there are any), then the catalogue. */
  threadSubjects(): readonly Subject[]
  /** The starting plan before the learner changes it. */
  plan(): Plan
  planGoals(): readonly string[]
  /** Solids lab: slider ranges (the prediction is the core's lab pack). */
  lab(): LabContent
  /** Topics of each goal in learning order, keyed by goal name. */
  planTracks(): Readonly<Record<string, readonly PlanId[]>>
  /** Topics each topic builds on (the plan graph's prerequisites). */
  topicRequires(topic: string): readonly PlanId[]
  /** Step name of week 1..4. */
  planSteps(): readonly string[]
  /** What the learner has done in a topic (zeros when nothing yet), from the core's receipts. */
  topicEvidence(topic: PlanId): TopicEvidence
  skills(group?: Skill['group']): readonly Skill[]
}

/** The group of the learner's own topics, named in the interface language. */
const mine = (): Subject => ({ ...demo.mySubject, name: t('shell.myTopics') })

function ownThreads(): LearnerThread[] {
  return data.threads
    .filter((th) => th.kind === 'own' && !th.archived)
    .sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.updated_utc - a.updated_utc || b.created_utc - a.created_utc)
    .map((th): LearnerThread => ({ id: th.id, topic: null, title: th.title, updatedUtc: th.updated_utc, pinned: th.pinned }))
}

function evidence(topic: PlanId): TopicEvidence {
  const pack = data.pack(topic)
  if (!pack) return demo.noEvidence
  const ids = new Set(pack.tasks.map((x) => x.id))
  const receipts = data.receipts(topic)
  const solved = [...data.solvedTasks(topic)].filter((id) => ids.has(id))
  const stepsTotal = pack.tasks.length
  const done = stepsTotal > 0 && solved.length >= stepsTotal
  const last = receipts.filter((r) => r.receipt.solved).reduce((m, r) => Math.max(m, r.at), 0)
  return {
    stepsDone: Math.min(solved.length, stepsTotal),
    stepsTotal,
    attempts: receipts.length,
    assisted: receipts.some((r) => r.receipt.hints_at_submission > 0 || r.receipt.correct === false),
    solvedMinutesAgo: done ? Math.max(0, Math.floor((data.now - last) / 60_000)) : undefined,
  }
}

export const content: ContentSource = {
  now: () => new Date(data.now),
  subjects: () => demo.subjects,
  subject: (id) => (id === 'mine' ? mine() : (demo.subjects.find((s) => s.id === id) ?? demo.subjects[0])),
  topics: () => demo.topics,
  topic: (id) => (id ? demo.topicById(id) : undefined),
  lesson: (id) => sceneLesson(id, demo.lessons[id]),
  sceneState: (id, value, shift = 0) => demo.sceneState(id, value, shift),
  threads: () =>
    demo.topics.map((tp) => {
      const id = threadIdOf(tp.id as BuiltinTopic)
      return { id, topic: tp.id, updatedUtc: data.threadSummary(id)?.updated_utc ?? null }
    }),
  thread: (id) => content.threads().find((th) => th.id === id) ?? ownThreads().find((th) => th.id === id),
  learnerThreads: ownThreads,
  startTopicNow: (prompt) => {
    const text = prompt.text.trim()
    if (!text) return null
    const id = newTopicId()
    const created = data.createOwnNow(id, demo.titleFrom(text))
    pendingInitialPrompt.put(id, { text, mode: prompt.mode })
    const saved = created.then(async (ok) => {
      if (ok) await data.call(() => pendingInitialPrompt.save(id))
      else pendingInitialPrompt.forget(id)
      return ok
    })
    return { id, saved }
  },
  startTopic: async (prompt) => {
    const text = prompt.text.trim()
    if (!text) return null
    const id = newTopicId()
    if (!(await data.call(() => data.createOwn(id, demo.titleFrom(text))))) return null
    pendingInitialPrompt.put(id, { text, mode: prompt.mode })
    // Saved before the topic opens, so nothing else writes its state at the same time. A refusal
    // is shown; the question then lives in this window only.
    await data.call(() => pendingInitialPrompt.save(id))
    return ownThreads().find((th) => th.id === id) ?? null
  },
  threadTitle: (th) => (th.topic ? topicTitle(th.topic) : th.title),
  threadSubject: (th) => {
    const tp = th.topic ? demo.topicById(th.topic) : undefined
    return tp ? content.subject(tp.subject) : mine()
  },
  threadSubjects: () => (ownThreads().length ? [mine(), ...demo.subjects] : demo.subjects),
  plan: () => demo.plan,
  planGoals: () => demo.planGoals,
  lab: () => demo.lab,
  planTracks: () => demo.planTracks,
  topicRequires: (topic) => demo.topicRequires[topic as PlanId] ?? [],
  planSteps: () => demo.planSteps,
  topicEvidence: evidence,
  skills: (group) => (group ? demo.skillsInGroup(group) : demo.skills),
}

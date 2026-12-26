// Folders, places and goals of the web demo, kept in the web store (webstore.ts) with the rules
// of the host commands. No model here: a route cannot be drafted and topics are not labelled.
import { SUBJECTS, type Folder, type Goal, type GoalDraft, type Subject } from './places'
import type { PlacesAdapter } from './places-native'
import { goalViews, skillRows, threadFacts, type LearnerFacts, type PlacesCore, type StoredGoal } from './places-core'
import { markOps, validateMarks, type MarkData, type MarksCore } from './webstore-marks'
import type { AsideStore } from './webstore-aside'
import { bind, checkId, count, invalid, notFound, record } from './webstore-checks'
import { localDayStart } from '../format'
import type { ThreadSummary } from './wire'

/** The part of the stored data this module owns, beside the threads it places. */
export interface PlaceData {
  threads: ThreadSummary[]
  folders: Folder[]
  goals: StoredGoal[]
}

export interface PlaceStore<D extends PlaceData> {
  read<T>(f: (d: D) => T): T
  write<T>(change: (d: D) => T): T
  now(): number
  /** Review memory, answers and runs, as the core reads them. */
  history(d: D): Pick<LearnerFacts, 'reviews' | 'sessions' | 'review_answers' | 'runs' | 'withdrawn'>
  /** What a topic keeps on this device only. */
  aside: AsideStore
}

const FOLDER_KEYS = ['id', 'name', 'subject', 'test_date', 'created_utc']
const GOAL_KEYS = ['id', 'name', 'about', 'subject', 'folder_id', 'steps', 'created_utc']
const STEP_KEYS = ['id', 'title', 'about', 'minutes', 'requires', 'known', 'thread_id']

function checkSubject(v: unknown): Subject {
  if (!SUBJECTS.includes(v as Subject)) throw invalid('subject', 'is not a subject')
  return v as Subject
}

/** The bounds of a folder are the core's, as the host applies them. */
const checkFolder = (core: PlacesCore, f: { name: unknown; subject: unknown; test_date: unknown }) =>
  bind(core.folderCheck, { name: f.name, subject: f.subject, test_date: f.test_date })

/** A stored route: the core checks the draft in it, this file the learner's marks on its steps. */
function checkGoal(core: PlacesCore, goal: StoredGoal): void {
  const steps = goal.steps.map((raw) => {
    const s = record(raw, STEP_KEYS, 'goal.step')
    if (typeof s.known !== 'boolean') throw invalid('step.known', 'must be true or false')
    if (s.thread_id !== null) checkId('step.thread_id', s.thread_id)
    return { id: s.id, title: s.title, about: s.about, minutes: s.minutes, requires: s.requires }
  })
  bind(core.goalCheck, { name: goal.name, about: goal.about, subject: goal.subject, steps })
}

/** The folders, the goals, every thread's folder and the marks on tasks: read at start and on every restore. */
export function validatePlaces(core: PlacesCore, d: { threads: unknown; folders: unknown; goals: unknown; task_marks: unknown }): void {
  validateMarks(d.task_marks)
  if (!Array.isArray(d.folders) || !Array.isArray(d.goals)) throw invalid('data', 'lists are missing')
  const folders = new Set<string>()
  for (const raw of d.folders) {
    const f = record(raw, FOLDER_KEYS, 'folder')
    const id = checkId('folder.id', f.id)
    if (folders.has(id)) throw invalid('folder.id', 'is not unique')
    checkFolder(core, f as { name: unknown; subject: unknown; test_date: unknown })
    count('folder.created_utc', f.created_utc)
    folders.add(id)
  }
  const goals = new Set<string>()
  for (const raw of d.goals) {
    const g = record(raw, GOAL_KEYS, 'goal')
    const id = checkId('goal.id', g.id)
    if (goals.has(id)) throw invalid('goal.id', 'is not unique')
    if (g.folder_id !== null && !folders.has(g.folder_id as string)) throw invalid('goal.folder_id', 'names no folder')
    count('goal.created_utc', g.created_utc)
    if (!Array.isArray(g.steps)) throw invalid('goal.steps', 'must be a list')
    checkGoal(core, g as unknown as StoredGoal)
    goals.add(id)
  }
  for (const th of d.threads as ThreadSummary[])
    if (th.folder_id != null && !folders.has(th.folder_id)) throw invalid('thread.folder_id', 'names no folder')
}

/** Folders and goals both sides hold under one id with other values: the local one stays. */
export function placeConflicts(here: PlaceData, incoming: PlaceData): { folders: string[]; goals: string[] } {
  const differ = <T extends { id: string }>(mine: T[], theirs: T[]) =>
    theirs.filter((x) => mine.some((y) => y.id === x.id && JSON.stringify(y) !== JSON.stringify(x))).map((x) => x.id)
  return { folders: differ(here.folders, incoming.folders), goals: differ(here.goals, incoming.goals) }
}

/** A merged restore: folders and goals new here come in; no thread points at a missing folder. */
export function mergePlaces(d: PlaceData, incoming: PlaceData): void {
  for (const f of incoming.folders) if (!d.folders.some((x) => x.id === f.id)) d.folders.push(f)
  for (const g of incoming.goals) if (!d.goals.some((x) => x.id === g.id)) d.goals.push(g)
  const known = new Set(d.folders.map((f) => f.id))
  for (const th of d.threads) if (th.folder_id != null && !known.has(th.folder_id)) th.folder_id = null
}

/** A deleted thread: the steps tied to it are free again. */
export function forgetThread(d: PlaceData, threadId: string): void {
  for (const g of d.goals) for (const s of g.steps) if (s.thread_id === threadId) s.thread_id = null
}

const newId = (prefix: string, now: number) => `${prefix}-${now.toString(36)}-${Math.random().toString(36).slice(2, 8)}`

function folderOf(d: PlaceData, id: string): Folder {
  const f = d.folders.find((x) => x.id === id)
  if (!f) throw notFound('folder')
  return f
}

/** The draft as a stored goal; a step that keeps its id keeps what the learner did with it. */
function stored(draft: GoalDraft, old: StoredGoal | undefined, id: string, folder_id: string | null, now: number): StoredGoal {
  return {
    id,
    name: draft.name,
    about: draft.about,
    subject: draft.subject,
    folder_id,
    created_utc: old?.created_utc ?? now,
    steps: draft.steps.map((s) => {
      const was = old?.steps.find((x) => x.id === s.id)
      return { id: s.id, title: s.title, about: s.about, minutes: s.minutes, requires: [...s.requires], known: was?.known ?? false, thread_id: was?.thread_id ?? null }
    }),
  }
}

type FolderOps = Pick<PlacesAdapter, 'folderList' | 'folderSave' | 'folderDelete' | 'threadPlace'>
type GoalOps = Pick<PlacesAdapter, 'goalDraft' | 'goalDraftCancel' | 'goalSave' | 'goalStep' | 'goalDelete'>

function folderOps<D extends PlaceData>(store: PlaceStore<D>, core: PlacesCore): FolderOps {
  return {
    folderList: async () => store.read((d) => structuredClone(d.folders)),
    folderSave: async (r) => {
      checkFolder(core, r)
      const { name, subject, test_date } = r
      return store.write((d) => {
        if (r.id === undefined) {
          const folder = { id: newId('dir', store.now()), name, subject, test_date, created_utc: store.now() }
          d.folders.push(folder)
          return { ...folder }
        }
        const folder = Object.assign(folderOf(d, r.id), { name, subject, test_date })
        // The folder decides the subject of its topics.
        for (const th of d.threads) if (th.folder_id === folder.id) th.subject = subject
        return { ...folder }
      })
    },
    folderDelete: async (r) => {
      store.write((d) => {
        const id = folderOf(d, r.id).id
        d.folders = d.folders.filter((f) => f.id !== id)
        // The topics and the plans stay, under the subject.
        for (const th of d.threads) if (th.folder_id === id) th.folder_id = null
        for (const g of d.goals) if (g.folder_id === id) g.folder_id = null
      })
    },
    threadPlace: async (r) => {
      checkId('thread_id', r.thread_id)
      const subject = checkSubject(r.subject)
      store.write((d) => {
        const th = d.threads.find((t) => t.id === r.thread_id)
        if (!th) throw notFound('thread')
        th.subject = r.folder_id === null ? subject : folderOf(d, r.folder_id).subject
        th.folder_id = r.folder_id
      })
    },
  }
}

function goalOps<D extends PlaceData>(store: PlaceStore<D>, core: PlacesCore, view: (goal: StoredGoal) => Goal): GoalOps {
  return {
    goalDraft: async () => ({ status: 'failed', code: 'needs_model' }),
    goalDraftCancel: async () => undefined,
    goalSave: async (r) => {
      const saved = store.write((d) => {
        const old = r.id === undefined ? undefined : d.goals.find((g) => g.id === r.id)
        if (r.id !== undefined && !old) throw notFound('goal')
        if (r.folder_id !== null) folderOf(d, r.folder_id)
        const goal = stored(r.draft, old, old?.id ?? newId('g', store.now()), r.folder_id, store.now())
        checkGoal(core, goal)
        d.goals = old ? d.goals.map((g) => (g.id === goal.id ? goal : g)) : [...d.goals, goal]
        return goal
      })
      return view(saved)
    },
    goalStep: async (r) => {
      const saved = store.write((d) => {
        const goal = d.goals.find((g) => g.id === r.goal_id)
        const step = goal?.steps.find((s) => s.id === r.step_id)
        if (!goal || !step) throw notFound('goal step')
        if (r.known !== undefined) step.known = r.known
        if (r.thread_id !== undefined) step.thread_id = r.thread_id === null ? null : checkId('thread_id', r.thread_id)
        return goal
      })
      return view(saved)
    },
    goalDelete: async (r) => {
      store.write((d) => {
        if (!d.goals.some((g) => g.id === r.id)) throw notFound('goal')
        d.goals = d.goals.filter((g) => g.id !== r.id)
      })
    },
  }
}

export function createWebPlaces<D extends PlaceData & MarkData>(store: PlaceStore<D>, core: PlacesCore & MarksCore): PlacesAdapter {
  const facts = (d: D, day_start_utc: number): LearnerFacts => ({
    day_start_utc,
    now: store.now(),
    ...store.history(d),
    threads: threadFacts(d.threads),
    folders: d.folders,
  })
  const view = (goal: StoredGoal): Goal => store.read((d) => goalViews(core, facts(d, localDayStart(new Date(store.now()))), [goal])[0])

  return {
    computed: !!core.skillList,
    ...folderOps(store, core),
    skillList: async (r) => store.read((d) => skillRows(core, facts(d, r.day_start_utc))),
    goalList: async (r) => store.read((d) => goalViews(core, facts(d, r.day_start_utc), d.goals)),
    ...goalOps(store, core, view),
    ...markOps(store, core),
    threadAsideGet: store.aside.threadAsideGet,
    threadAsidePut: store.aside.threadAsidePut,
    topicLabel: async () => ({ status: 'skipped', code: 'needs_model' }),
  }
}

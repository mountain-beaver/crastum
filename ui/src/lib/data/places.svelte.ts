import { SUBJECTS, type Folder, type FolderSave, type PlacesPort, type SkillRow, type Subject, type TaskRef, type WithdrawnTask } from '../bridge/places'
import { inLanguage, t } from '../i18n'
import { lessonOf, lessonOfThread } from '../lessons/registry'
import { toast } from '../ui/toast.svelte'
import type { ThreadSummary } from '../bridge/wire'
import { localDayStart } from '../format'
import { router } from '../router/router.svelte'
import { data, threadIdOf } from './app.svelte'
import { newTopics } from './new-topics'
import { Optimistic } from './optimistic'
import { topicTitle } from './topic-title'
import { deleteTopic } from './topics'
import { stopReplies } from '../../screens/lesson/replies'

type Summary = ThreadSummary & { folder_id?: string | null }
type Place = Pick<Summary, 'subject' | 'folder_id' | 'placed'>
type Edit = Pick<Folder, 'name' | 'subject' | 'test_date'>

const editOf = ({ name, subject, test_date }: Folder): Edit => ({ name, subject, test_date })

/** Only the fields the row has: a `folder_id` that is there at all says "placed" (web store). */
function placeFields({ subject, folder_id, placed }: Summary): Place {
  return { subject, ...(folder_id === undefined ? {} : { folder_id }), ...(placed === undefined ? {} : { placed }) }
}

function showPlace(id: string, place: Place) {
  data.threads = data.threads.map((th) => {
    if (th.id !== id) return th
    const { folder_id: _folder, placed: _placed, ...rest } = th as Summary
    return { ...rest, ...place }
  })
}

/** The learner chose where this thread stands. The app says so; the web store has `folder_id` only from then on. */
export const isPlaced = (th: ThreadSummary): boolean => th.placed ?? Object.hasOwn(th, 'folder_id')

/** The name in a list of topics: of a ready lesson in the interface language, else the learner's own. */
export function threadName(th: ThreadSummary): string {
  const lesson = lessonOfThread(th.id)
  return lesson ? inLanguage(lessonOf(lesson).title) : topicTitle(th.topic, th.title)
}

/** The thread on screen, whether it opens as a conversation or as the page of a lesson. */
export function openThreadId(): string | null {
  if (router.area === 'course' && router.tab) return threadIdOf(router.tab)
  return router.area === 'lesson' ? router.threadId : null
}

/** Where "Move to" starts from: an unplaced lesson can go under its own subject too. */
export const placeOfThread = (th: ThreadSummary | undefined) => (th && (th.kind === 'own' || isPlaced(th)) ? th : undefined)

/** Topics of the learner, and the ready lessons they placed, under their folders and subjects. */

export function groupTopics(threads: readonly Summary[], folders: Folder[], skills: SkillRow[], connected: boolean) {
  if (!connected) {
    folders = []
    skills = []
  }
  const groups = SUBJECTS.map((subject) => ({
    subject,
    due: skills.filter((s) => s.subject === subject && s.due).length,
    topics: [] as Summary[],
    folders: folders.filter((f) => f.subject === subject).map((folder) => ({ folder, topics: [] as Summary[] })),
  }))
  const listed = threads.filter((th) => !th.archived && (th.kind === 'own' || (connected && isPlaced(th))))
    .sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.updated_utc - a.updated_utc || b.created_utc - a.created_utc)
  const byId = new Map(groups.flatMap((g) => g.folders.map((f) => [f.folder.id, f] as const)))
  for (const th of listed) {
    const folder = connected && th.folder_id ? byId.get(th.folder_id) : undefined
    const group = groups.find((g) => g.subject === (connected ? th.subject : 'other')) ?? groups.at(-1)!
    const target = folder ?? group
    target.topics.push(th)
  }
  return groups.filter((g) => g.folders.length || g.topics.length || g.due)
}

export function daysLeft(date: string | null, now: number) {
  if (!date) return null
  const today = new Date(now)
  const start = Date.UTC(today.getFullYear(), today.getMonth(), today.getDate())
  return Math.round((Date.parse(date) - start) / 86400000)
}

// Archive first so closing the app during the undo window cannot bring the topic back.
export function deferredDelete(remove: () => Promise<boolean>, restore: () => Promise<void>) {
  let settled = false
  return async (undo: boolean) => {
    if (settled) return
    settled = true
    if (undo || !(await remove())) await restore()
  }
}

class Places {
  port = $state.raw<PlacesPort | null>(null)
  /** Whether the folders and skills on screen are read, still coming, or refused. */
  status = $state<'loading' | 'ready' | 'failed'>('loading')
  /** False while nothing computes skills (the web demo without the core's binding). */
  computed = $state(false)
  #all = $state.raw<Folder[]>([])
  /** Folders deleted but still in their undo window. */
  #hidden = $state.raw<string[]>([])
  folders = $derived(this.#all.filter((f) => !this.#hidden.includes(f.id)))
  skills = $state.raw<SkillRow[]>([])
  withdrawn = $state.raw<WithdrawnTask[]>([])
  groups = $derived(groupTopics(data.threads, this.folders, this.skills, this.port !== null))
  due = $derived(this.skills.filter((s) => s.due).length)
  #version = 0
  #withdrawnVersion = 0
  #restoring = new Set<string>()
  #deleting: { toastId: number; finish: (undo: boolean) => Promise<void> } | null = null

  async refresh(port = this.port) {
    const version = ++this.#version
    if (this.port !== port) {
      this.port = port
      this.computed = !!port && ((port as { computed?: boolean }).computed ?? true)
      this.#all = []
      this.skills = []
      this.withdrawn = []
    }
    if (!port) {
      this.status = 'ready'
      return
    }
    const result = await data.call(() => Promise.all([
      port.folderList(),
      port.skillList({ day_start_utc: localDayStart(new Date()) }),
      port.withdrawnList ? port.withdrawnList() : Promise.resolve([]),
    ]))
    if (version !== this.#version) return
    this.status = result ? 'ready' : 'failed'
    if (!result) return
    const [folders, skills, withdrawn] = result
    // A read that overtook a change still on its way does not undo it on screen.
    this.#all = folders.map((f) => ({ ...f, ...this.#edits.shown(f.id) }))
    this.skills = skills
    this.withdrawn = withdrawn
  }

  /** Reloads only the list of tasks taken out of the review. */
  async refreshWithdrawn() {
    const port = this.port
    if (!port?.withdrawnList) return
    const version = ++this.#withdrawnVersion
    try {
      const list = await port.withdrawnList()
      if (version === this.#withdrawnVersion && this.port === port) this.withdrawn = list
    } catch {
      // Leave the previous list on screen if the background refresh fails.
    }
  }

  /** Puts a withdrawn task back into the review and reloads skills and the withdrawn list. */
  async restoreTask(ref: TaskRef): Promise<boolean> {
    const port = this.port
    if (!port) return false
    const key = `${ref.pack_id}/${ref.task_id}`
    if (this.#restoring.has(key)) return false
    this.#restoring.add(key)
    try {
      await port.taskRestore(ref)
      const [skills, withdrawn] = await Promise.all([
        port.skillList({ day_start_utc: localDayStart(new Date()) }),
        port.withdrawnList ? port.withdrawnList() : Promise.resolve([]),
      ])
      if (this.port === port) {
        this.skills = skills
        this.withdrawn = withdrawn
      }
      return true
    } catch {
      toast.show(t('practice.task.restoreFailed'), { tone: 'alert' })
      return false
    } finally {
      this.#restoring.delete(key)
    }
  }

  // Where a topic stands and what a folder is called are on screen at the press.
  #moves = new Optimistic<Place>()
  #edits = new Optimistic<Edit>()

  /**
   * A new folder, or with an `id` the changed one. A change is returned at once and stored after
   * (a refusal rolls it back and is shown); a new folder waits for the id the store gives it.
   */
  async save(input: FolderSave) {
    const port = this.port
    if (!port) return null
    const old = this.#all.find((f) => f.id === input.id)
    if (!old) {
      const folder = await data.call(() => port.folderSave(input))
      if (folder) await this.refresh()
      return folder
    }
    const next: Folder = { ...old, name: input.name, subject: input.subject, test_date: input.test_date }
    void data.call(async () => {
      await this.#edits.set(old.id, editOf(next), editOf(old), (e) => this.#showFolder(old.id, e), async (e) => {
        await port.folderSave({ id: old.id, ...e })
      })
      if (this.#edits.shown(old.id)) return
      await this.#reread(old.id)
      await this.refresh()
    })
    return next
  }

  /** A folder that changes subject takes its topics with it. */
  #showFolder(id: string, edit: Edit) {
    this.#all = this.#all.map((f) => (f.id === id ? { ...f, ...edit } : f))
    data.threads = data.threads.map((th) =>
      (th as Summary).folder_id === id && th.subject !== edit.subject ? { ...th, subject: edit.subject } : th)
  }

  async #reread(folderId: string) {
    for (const th of data.threads) if ((th as Summary).folder_id === folderId) await data.call(() => data.refresh(th.id))
  }

  /** Deletes a folder with a way back: it goes for good when the offer to undo does. */
  removeFolder(folder: Folder) {
    const port = this.port
    if (!port) return
    this.#commit()
    this.#hidden = [...this.#hidden, folder.id]
    const finish = deferredDelete(async () => {
      const ok = !!(await data.call(async () => (await port.folderDelete({ id: folder.id }), true)))
      if (ok) await this.refresh()
      return ok
    }, async () => {
      this.#hidden = this.#hidden.filter((id) => id !== folder.id)
    })
    const toastId = toast.show(t('shell.place.folderDeleted'), { action: { label: t('shell.place.undo'), run: () => void finish(true) } })
    this.#deleting = { toastId, finish }
  }

  /** Called with the toast on screen: a replaced or closed offer to undo ends the deletion. */
  settle(toastId: number | undefined) {
    if (this.#deleting && this.#deleting.toastId !== toastId) this.#commit()
  }

  #commit() {
    const pending = this.#deleting
    this.#deleting = null
    void pending?.finish(false)
  }

  async move(id: string, subject: Subject, folder_id: string | null) {
    const port = this.port
    if (!port) return false
    const put = async (place: Place) => {
      if (!(await newTopics.stored(id))) return
      await port.threadPlace({ thread_id: id, subject: place.subject as Subject, folder_id: place.folder_id ?? null })
    }
    const now = data.threadSummary(id)
    const next = { subject, folder_id, placed: true }
    return !!await data.call(async () => {
      // A ready lesson that was never opened has no row to move yet.
      if (now) await this.#moves.set(id, next, placeFields(now), (place) => showPlace(id, place), put)
      else await put(next)
      if (!this.#moves.shown(id)) await data.refresh(id)
      return true
    })
  }

  async remove(id: string) {
    const open = router.area === 'lesson' && router.threadId === id
    await router.leaveThread(id)
    // On screen first, stored after; a refusal brings the row back.
    const show = (archived: boolean) => {
      data.threads = data.threads.map((th) => th.id === id ? { ...th, archived } : th)
    }
    show(true)
    // A deleted topic asks the model nothing more, also while Undo is on offer.
    await stopReplies(id)
    const archive = async (archived: boolean) => {
      show(archived)
      if (!(await newTopics.stored(id))) return false
      const row = await data.call((p) => p.threadArchive({ thread_id: id, archived }))
      if (row) data.threads = data.threads.map((th) => th.id === id ? row : th)
      else show(!archived)
      return !!row
    }
    if (!await archive(true)) {
      if (open && router.area === 'start') router.openThread(id)
      return null
    }
    return deferredDelete(() => deleteTopic(id), async () => { await archive(false) })
  }
}

export const places = new Places()

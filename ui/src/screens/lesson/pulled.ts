// Shows what a sync brought (docs/sync.md) in the screens that are open. Nothing the learner
// is typing, answering or waiting for is replaced.
import type { SyncApplied } from '../../lib/bridge/sync'
import { data } from '../../lib/data/app.svelte'
import { router } from '../../lib/router/router.svelte'
import { theme } from '../../lib/theme/theme.svelte'
import { mapStore } from '../plan/map.svelte'
import { practice } from '../practice/practice.svelte'
import { review } from '../practice/review.svelte'
import { storage } from '../settings/storage.svelte'
import { demoStorage } from '../../lib/demo/storage'
import { takeNote } from './session'
import { chatOf, openThreads, type ChatMessage, type LessonThread } from './state.svelte'

/** The stored conversation, with the messages of this window as they are: a reply that is
 *  still arriving writes into its own object. */
export function mergeChat(th: LessonThread) {
  const detail = data.details[th.id]
  if (!detail || !th.chatLoaded) return
  const mine = new Map(th.messages.map((m) => [m.id, m]))
  const stored = chatOf(detail.messages)
  // A drawing made anew on another device; the rest of a finished reply never changes.
  const anew = (m: ChatMessage) => JSON.stringify(m.chat?.visuals.map((v) => v.redraw ?? null))
  for (const m of stored) {
    const here = mine.get(m.id)
    if (here?.chat?.state === 'done' && m.chat?.state === 'done' && anew(here) !== anew(m)) here.chat.visuals = m.chat.visuals
  }
  const ids = new Set(stored.map((m) => m.id))
  const next = [...stored.map((m) => mine.get(m.id) ?? m), ...th.messages.filter((m) => !ids.has(m.id))]
  if (next.length !== th.messages.length || next.some((m, i) => m.id !== th.messages[i].id)) th.messages = next
}

let queue: Promise<void> = Promise.resolve()

/** Runs one after another: two reads at once could leave the older one on screen. */
export function showPulled(a: SyncApplied): Promise<void> {
  queue = queue.then(() => show(a)).catch(() => undefined)
  return queue
}

async function show(a: SyncApplied) {
  await data.pulled(a)
  for (const th of openThreads()) {
    if (!th.loaded) continue
    if (a.all || a.threads.includes(th.id)) mergeChat(th)
    if (a.all || a.threads.includes(th.id) || a.notes.includes(`n-${th.id}`)) takeNote(th)
  }
  if (a.all || a.settings) {
    const want = data.prefs.theme
    const before = demoStorage.get('theme')
    if (want !== theme.preference && theme.set(want)) storage.noteTheme(want, before)
  }
  if (a.all || a.reviews || a.threads.length) {
    if (mapStore.map) void mapStore.load()
    practice.sync()
    if (review.queue && !review.answered && !review.busy) void review.load()
  }
  // The open topic may have been deleted on another computer.
  router.settle()
}

// What the sidebar menu does to the learner's own topics. Each call resolves to whether it
// worked; a refusal is already shown to the learner.
import { cleanTitle } from '../demo'
import { router } from '../router/router.svelte'
import { stopReplies } from '../../screens/lesson/replies'
import { t } from '../i18n'
import { toast } from '../ui'
import { data } from './app.svelte'
import { pendingInitialPrompt } from './initial-prompt.svelte'

const done = async (work: () => Promise<void>) => (await data.call(async () => (await work(), true))) ?? false

/** An empty name, or the same one, changes nothing. */
export async function renameTopic(id: string, title: string): Promise<boolean> {
  const clean = cleanTitle(title)
  if (!clean) return false
  if (clean === data.threadSummary(id)?.title) return true
  return done(() => data.renameThread(id, clean))
}

export function pinTopic(id: string, pinned: boolean): Promise<boolean> {
  return done(() => data.pinThread(id, pinned))
}

/** Saves the conversation as a Markdown file where the learner says; a cancelled dialog is silent. */
export async function exportTopic(id: string): Promise<void> {
  const saved = await data.call((p) => p.threadExportMarkdown({ thread_id: id }))
  if (saved) toast.show(t('shell.topic.exported', { name: saved.file_name }))
}

/** Leaves the topic first when it is open, so nothing is saved to it after it is gone. */
export async function deleteTopic(id: string): Promise<boolean> {
  const open = router.area === 'lesson' && router.threadId === id
  await router.leaveThread(id)
  // Its reply is stored before the topic goes, so Undo brings both back.
  await stopReplies(id)
  const ok = await done(() => data.deleteThread(id))
  if (ok) pendingInitialPrompt.forget(id)
  // Refused: the topic is still there, so the learner goes back to it.
  else if (open && router.area === 'start') router.openThread(id)
  return ok
}

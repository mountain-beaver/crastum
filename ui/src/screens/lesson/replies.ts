// One reply flow per topic, kept for the window and not for the screen: a reply goes on while the
// learner looks elsewhere and is there when they come back. Stop ends it, and whatever takes the
// topic or its data away (delete, restore).

import { clearNewAnswer, replyStateOf, resetReplyStates, setReplyState, type ReplyState } from './replies.svelte'

export { clearNewAnswer, replyStateOf, resetReplyStates, setReplyState, type ReplyState }

export interface Flow {
  readonly phase: string
  stop(): void
}

const flows = new Map<string, { of: object; flow: Flow }>()

/** The flow of this topic, made on first use. A topic read anew gets a new one. */
export function flowFor<F extends Flow>(thread: { id: string }, make: () => F): F {
  const kept = flows.get(thread.id)
  if (kept?.of === thread) return kept.flow as F
  // Later: this runs while a screen derives its state, and stopping writes some.
  if (kept) queueMicrotask(() => kept.flow.stop())
  const flow = make()
  flows.set(thread.id, { of: thread, flow })
  return flow
}

/** Stops the replies (of one topic, or all) and waits, at most `wait` ms, until the host stored them. */
export async function stopReplies(threadId?: string, wait = 5000): Promise<void> {
  const some = [...flows].filter(([id]) => threadId === undefined || id === threadId).map(([, kept]) => kept.flow)
  for (const flow of some) flow.stop()
  const until = Date.now() + wait
  while (some.some((flow) => flow.phase !== 'idle') && Date.now() < until) await new Promise((r) => setTimeout(r, 20))
  for (const [id, kept] of flows) {
    if ((threadId === undefined || id === threadId) && kept.flow.phase === 'idle') setReplyState(id, null)
  }
}

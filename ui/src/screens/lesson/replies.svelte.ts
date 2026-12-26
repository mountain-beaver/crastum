// Reactive per-topic reply status for the sidebar topic list (V3): lives in window memory,
// shows "answering" while a reply is streaming and "new" when a reply finishes while another
// topic or screen is open. Cleared when the topic is opened.
import { SvelteMap } from 'svelte/reactivity'

export type ReplyState = 'answering' | 'new'

const states = new SvelteMap<string, ReplyState>()

export function replyStateOf(threadId: string): ReplyState | null {
  return states.get(threadId) ?? null
}

export function setReplyState(threadId: string, state: ReplyState | null): void {
  if (state === null) states.delete(threadId)
  else states.set(threadId, state)
}

export function clearNewAnswer(threadId: string): void {
  if (states.get(threadId) === 'new') states.delete(threadId)
}

export function resetReplyStates(): void {
  states.clear()
}

// `pendingInitialPrompt`: the question typed on Start, handed to the topic it opened (D-105).
// It is in memory at once, so the topic shows it on the same frame, and in the topic's saved
// state soon after, so a restart keeps it. The chat (Session 4) calls `take` to send it once.
import { data } from './app.svelte'
import type { InitialPrompt } from './initial-prompt'

export type { InitialPrompt, StartMode } from './initial-prompt'

class PendingInitialPrompt {
  #fresh: Record<string, InitialPrompt> = $state.raw({})
  /** Topics that already decided whether to send their question by themselves. */
  #decided = new Set<string>()

  put(threadId: string, prompt: InitialPrompt) {
    this.#decided.delete(threadId)
    this.#fresh = { ...this.#fresh, [threadId]: prompt }
  }

  /** The question waiting in this topic, if any. */
  of(threadId: string): InitialPrompt | undefined {
    return this.#fresh[threadId] ?? data.viewOf(threadId).initial_prompt
  }

  /**
   * True once, for a question typed in this window just now: the topic sends it at once. After
   * that (declined, no model yet, the topic opened again) it waits for the learner.
   */
  claim(threadId: string): boolean {
    if (this.#decided.has(threadId) || !(threadId in this.#fresh)) return false
    this.#decided.add(threadId)
    return true
  }

  /** Writes the question to the topic's saved state (the topic exists in the store by now). */
  async save(threadId: string) {
    const prompt = this.#fresh[threadId]
    if (!prompt) return
    // Read first: a later save of the draft then keeps this view instead of writing over it.
    if (!data.details[threadId]) await data.refresh(threadId)
    if (this.#fresh[threadId] !== prompt) return
    await data.saveThreadState(threadId, () => ({ view: { ...data.viewOf(threadId), initial_prompt: prompt } }))
  }

  /** Hands the question over for sending: it no longer waits, here or after a restart. */
  async take(threadId: string): Promise<InitialPrompt | undefined> {
    const prompt = this.of(threadId)
    if (!prompt) return undefined
    this.forget(threadId)
    if (data.viewOf(threadId).initial_prompt) {
      await data.saveThreadState(threadId, () => {
        const { initial_prompt: _sent, ...view } = data.viewOf(threadId)
        return { view }
      })
    }
    return prompt
  }

  /** Drops the copy in memory (the topic was deleted). */
  forget(threadId: string) {
    const { [threadId]: _gone, ...rest } = this.#fresh
    this.#fresh = rest
    this.#decided.delete(threadId)
  }
}

export const pendingInitialPrompt = new PendingInitialPrompt()

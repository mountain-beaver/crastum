// The question that starts a topic, as it is kept in the topic's saved state (`view`).

/** How the tutor should answer it: an explanation, or guiding questions. */
export type StartMode = 'explain' | 'guided'

export interface InitialPrompt {
  text: string
  mode: StartMode
}

/** Longest question (the host's limit for one chat message, crates/tutor/src/chat.rs). */
export const MAX_PROMPT = 4000

/** Stored JSON is from a file or another version: anything else than a prompt is dropped. */
export function asInitialPrompt(v: unknown): InitialPrompt | undefined {
  const p = v as { text?: unknown; mode?: unknown } | null | undefined
  if (!p || typeof p !== 'object' || typeof p.text !== 'string' || !p.text.trim()) return undefined
  // By code points, as the field counts them: never half of an emoji.
  return { text: [...p.text].slice(0, MAX_PROMPT).join(''), mode: p.mode === 'guided' ? 'guided' : 'explain' }
}

// Words that a button of the app puts into the conversation ("Simpler", "Explain sin 40°"). They are
// in the language of the interface, so they do not choose the language of the reply.
import { t } from '../../lib/i18n'

const FIXED = ['lesson.chat.justExplain', 'lesson.chat.example', 'lesson.chat.draw', 'lesson.chat.simpler'] as const
const sent = new Set<string>()

/** Remembers what a button sends, for a retry or another try of the same question as well. */
export function byButton(text: string): string {
  sent.add(text.trim())
  return text
}

export function fromButton(text: string): boolean {
  const words = text.trim()
  return sent.has(words) || FIXED.some((key) => t(key) === words)
}

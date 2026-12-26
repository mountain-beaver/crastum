// Titles of the learner's own topics (D-61, D-68 "My topics"): the learner's words, cleaned.
// The topics themselves are threads in the store (kind `own`).

/** Longest title in characters (code points); the start field enforces the same limit. */
export const MAX_TITLE = 120

/** Collapsed spaces, at most MAX_TITLE code points, no space left at either end. */
export function cleanTitle(text: string): string {
  return Array.from(text.replace(/\s+/g, ' ').trim()).slice(0, MAX_TITLE).join('').trim()
}

/** Longest title made from a question; the whole question stays in the conversation. */
export const MAX_QUESTION_TITLE = 72

/** A topic title from the learner's question: its words up to 72 characters, cut between words. */
export function titleFrom(question: string): string {
  const words = question.replace(/[\s\p{Cc}]+/gu, ' ').trim()
  const chars = Array.from(words)
  if (chars.length <= MAX_QUESTION_TITLE) return words
  const head = chars.slice(0, MAX_QUESTION_TITLE - 1).join('')
  // The next character says whether the cut fell between two words.
  const whole = chars[MAX_QUESTION_TITLE - 1] === ' '
  const space = head.lastIndexOf(' ')
  // One very long word (a link, a formula) is cut where it is.
  const cut = whole || space < MAX_QUESTION_TITLE / 2 ? head : head.slice(0, space)
  return `${cut.replace(/[\s.,;:!?–-]+$/, '')}…`
}

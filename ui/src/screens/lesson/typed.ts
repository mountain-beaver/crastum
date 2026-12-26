// The logic of a typed answer (TextAnswer.svelte): where the field stands in the sentence, and
// the German letters a keyboard without them needs.

export interface Gap {
  before: string
  after: string
}

const GAP = /_{2,}/

/** The sentence around its gap, when the prompt has exactly one run of two or more underscores. */
export function splitGap(prompt: string): Gap | null {
  const parts = prompt.split(GAP)
  return parts.length === 2 ? { before: parts[0], after: parts[1] } : null
}

export const isGerman = (lang: string | null): boolean => !!lang && /^de/i.test(lang)

export const LETTERS = ['ä', 'ö', 'ü', 'ß'] as const

/** The capital of a letter; ß has none that is typed. */
export const letterOf = (letter: string, shifted: boolean): string => (shifted && letter !== 'ß' ? letter.toUpperCase() : letter)

/** `letter` typed over the selection `start`..`end`: the new text and where the cursor lands. */
export function insertAt(text: string, start: number, end: number, letter: string): { text: string; caret: number } {
  return { text: text.slice(0, start) + letter + text.slice(end), caret: start + letter.length }
}

/** Width of the field in the sentence, in characters: it follows the text, never under six. */
export const gapChars = (text: string): number => Math.max(6, [...text].length + 1)

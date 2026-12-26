// Numbers as they are shown, with the typographic minus (U+2212). What a learner types is read
// by atlas-core alone (answer/number.rs).

/** Shows a number with the typographic minus; never "−0". */
export function formatAnswer(value: number): string {
  if (value === 0) return '0'
  return String(value).replace('-', '−')
}

/** Flips the leading minus of what is typed. An empty field becomes "−" (the user types the rest). */
export function toggleSign(raw: string): string {
  const text = raw.trimStart()
  if (text.startsWith('-') || text.startsWith('−')) return text.slice(1)
  return '−' + text.replace(/^\+/, '')
}

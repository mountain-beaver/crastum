// Numeric answers: parsing what a learner types and showing numbers with the
// typographic minus (U+2212).

const NUMBER = /^[+-]?(\d+\.?\d*|\.\d+)$/

/** Parses "12", "-3,5", "−3.5" or ".5". Returns null for anything that is not one plain number. */
export function parseAnswer(raw: string): number | null {
  const text = raw.trim().replace(/−/g, '-').replace(',', '.')
  if (!NUMBER.test(text)) return null
  const value = Number(text)
  return Number.isFinite(value) ? value : null
}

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

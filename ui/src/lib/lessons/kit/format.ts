// Numbers on a model, in the language of the lesson, with the typographic minus.
import { formatNumber, locale } from '../../i18n'
import type { PerLanguage } from '../../i18n/languages'

let text: PerLanguage<unknown> | null = null

/** The page names its lesson: without a text in the language on screen it is shown in English, and so are its numbers. */
export function numbersOf(texts: PerLanguage<unknown>): void {
  text = texts
}

function write(value: number, options: Intl.NumberFormatOptions): string {
  const english = text !== null && text[locale.current] === undefined
  const written = english ? new Intl.NumberFormat('en', options).format(value) : formatNumber(value, options)
  return written.replace(/^[-−]/, '−')
}

export function num(value: number, digits = 1): string {
  const rounded = Number(value.toFixed(digits))
  return write(Object.is(rounded, -0) ? 0 : rounded, { minimumFractionDigits: digits, maximumFractionDigits: digits })
}

/** The same number without zeros at its end. */
export function short(value: number, digits = 2): string {
  const rounded = Number(value.toFixed(digits))
  return write(Object.is(rounded, -0) ? 0 : rounded, { maximumFractionDigits: digits })
}

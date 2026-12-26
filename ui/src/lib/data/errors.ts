// Learner messages for refused calls of the content port (docs/ui-data.md, "Errors").
// Every store and core code of both hosts has a title and a body in the catalog; an unknown
// code falls back to `internal`. An expression answer the core could not read says where.
import { t, type MessageKey } from '../i18n'
import { PortError, toPortError } from '../bridge/port'
import type { ExpressionDetail, NotAskedDetail } from '../bridge/wire'

/** Codes of docs/storage.md, "Failures" (the gate checks each has a message). */
export const STORE_CODES = [
  'unsupported_version',
  'not_backup',
  'too_large',
  'invalid',
  'not_found',
  'conflict',
  'stale',
  'storage_full',
  'read_only',
  'busy',
  'corrupt',
  'write_failed',
  'unavailable',
  'session',
  'assessment',
  'plan',
  'pack',
  'file_failed',
  'tutor',
  'internal',
] as const

export type StoreCode = (typeof STORE_CODES)[number]

/** A key built from a code; every one of them is in the catalog (the gate checks it). */
const lookup = (key: string, params: Record<string, string | number> = {}) =>
  (t as unknown as (k: MessageKey, p: Record<string, string | number>) => string)(key as MessageKey, params)

function known(code: string): code is StoreCode {
  return (STORE_CODES as readonly string[]).includes(code)
}

export interface ErrorMessage {
  code: StoreCode
  title: string
  body: string
  retryable: boolean
}

/** Title and body of a refused call, in the interface language. */
export function errorMessage(e: unknown): ErrorMessage {
  const err = toPortError(e)
  const code: StoreCode = known(err.code) ? err.code : 'internal'
  return {
    code,
    // Worded where they are read: a failure kept in state follows the interface language.
    get title() {
      return lookup(`error.store.${code}.title`)
    },
    get body() {
      return lookup(`error.store.${code}.body`)
    },
    retryable: err.retryable,
  }
}

/** One line for a toast: the title, then what to do. */
export function errorLine(e: unknown): string {
  const m = errorMessage(e)
  return `${m.title}. ${m.body}`
}

const EXPRESSION_CODES = [
  'expr_empty',
  'expr_too_long',
  'expr_forbidden_token',
  'expr_unknown_name',
  'expr_syntax',
  'expr_bad_number',
  'expr_too_deep',
  'expr_too_complex',
] as const

/** Where and why an expression answer could not be read (review 01b, U3); null for other errors. */
export function expressionMessage(e: unknown): string | null {
  if (!(e instanceof PortError) || !e.answer || e.answer.kind === 'not_asked') return null
  return describeExpression(e.answer)
}

const NOT_ASKED: readonly NotAskedDetail['why'][] = ['other', 'case', 'spelling', 'separator', 'number', 'whole']

/** Why a typed answer was not taken as an attempt; null for every other failure. */
export function notAsked(e: unknown): NotAskedDetail['why'] | null {
  if (!(e instanceof PortError)) return null
  // The hosts carry answer details in `answer`; `detail` is read as well.
  for (const d of [e.answer, e.detail]) {
    const x = d as { kind?: unknown; why?: unknown } | undefined | null
    if (x?.kind === 'not_asked' && NOT_ASKED.includes(x.why as NotAskedDetail['why'])) return x.why as NotAskedDetail['why']
  }
  return null
}

export function describeExpression(d: ExpressionDetail): string {
  const code = (EXPRESSION_CODES as readonly string[]).includes(d.code) ? d.code : 'expr_syntax'
  const what = lookup(`error.expression.${code}`, { token: d.token ?? '' })
  if (d.at === undefined) return what
  return t('error.expression.at', { what, at: d.at + 1 })
}

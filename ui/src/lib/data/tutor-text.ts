// Learner text for tutor data: reason codes, provider kinds, sizes, draft problems and the
// plain-text form of a validated output. Output text is untrusted data: it is only ever
// rendered as text (never as HTML), quotes of the learner included.
import type { ProviderKind, ValidatedOutput } from '../bridge/tutor'
import { formatKilobytes } from '../format'
import { t, tn, type MessageKey } from '../i18n'

/** Every learner-facing reason code of the tutor (docs/tutor.md "Reason codes", PDF import, placement). */
export const TUTOR_REASONS = [
  // run outcome
  'valid',
  'invalid_output',
  'refused',
  'cancelled',
  // a stored part of a reply: the app closed before its end
  'closed',
  'timed_out_first_output',
  'timed_out_total',
  'consent_digest_mismatch',
  'consent_destination_changed',
  'consent_wrong_kind',
  'consent_repair_not_granted',
  'http_unauthorized',
  'http_not_found',
  'http_rate_limited',
  'http_server_error',
  'http_status',
  'redirect_refused',
  'network_unreachable',
  'malformed',
  'mismatched_id',
  'provider_error',
  'too_large',
  'spawn_failed',
  'cli_not_installed',
  'cli_not_authenticated',
  'cli_rate_limited',
  'cli_bad_args',
  'cli_timeout',
  'cli_failed',
  'tool_use',
  'missing_key',
  // ask and prepare
  'blocked_mode_tutor',
  'blocked_mode_hints',
  'blocked_assessment',
  'needs_model',
  'skill_off',
  'destination_bad_url',
  'destination_insecure_remote',
  'destination_not_loopback',
  'destination_relative_binary',
  'destination_bad_model',
  'destination_shell',
  'destination_bad_args',
  'override_invalid',
  'bad_request_id',
  'local_unavailable',
  'local_invalid',
  'request_invalid',
  // test connection
  'ok',
  // drafts
  'draft_invalid',
  // check understanding
  'practice_invalid',
  'practice_no_conversation',
  // the program of a custom CLI
  'program_not_picked',
  // an address the learner did not confirm
  'address_not_confirmed',
  // PDF import
  'not_pdf',
  'no_text',
  // clearing the generated mark
  'wrong_pack',
  'not_placement',
  'not_finished',
  'duplicate_item',
  'foreign_item',
  'goal_not_checked',
  'goal_not_passed',
  // host refusals of settings and keys
  'keyring_failed',
  'invalid',
  'unavailable',
  'internal',
  // names used before MVP v2, still in stored meter rows
  'network',
  'program_exit',
  'not_signed_in',
  'not_installed',
] as const

const lookup = (key: string, params: Record<string, string | number> = {}) =>
  (t as unknown as (k: MessageKey, p: Record<string, string | number>) => string)(key as MessageKey, params)

function known(code: string): boolean {
  return (TUTOR_REASONS as readonly string[]).includes(code)
}

/** One learner line for a reason code; an unknown code still names itself. */
export function reasonLine(code: string | null | undefined): string {
  const c = code ?? 'internal'
  return known(c) ? lookup(`tutor.reason.${c}`) : t('tutor.reason.unknown', { code: c })
}

export function kindName(kind: ProviderKind | string): string {
  // The core spells OpenAI-compatible `open_ai_compatible` (serde snake_case); both are named.
  const k = kind === 'open_ai_compatible' ? 'openai_compatible' : kind
  const kinds = ['anthropic', 'openai_compatible', 'ollama', 'claude_cli', 'gemini_cli', 'codex_cli', 'custom_cli']
  return kinds.includes(k) ? lookup(`tutor.kind.${k}`) : kind
}

export function sizeText(bytes: number): string {
  return formatKilobytes(bytes)
}

/** Dollars with two decimals, small amounts with two significant digits. */
export function usdText(n: number): string {
  return n >= 0.01 || n === 0 ? n.toFixed(2) : n.toPrecision(2)
}

/** The cost meter's session line ("1 request · 10 in · 2 out · $0.01"). */
export function meterTotalLine(s: { requests: number; input_tokens: number; output_tokens: number; estimated_usd: number }): string {
  return t('settings.meter.total', {
    requests: tn('settings.meter.requests', s.requests),
    input: s.input_tokens,
    output: s.output_tokens,
    usd: usdText(s.estimated_usd),
  })
}

/** The cost meter's all-time line. */
export function meterAllTimeLine(s: { requests: number; estimated_usd: number }): string {
  return t('settings.meter.allTime', { requests: tn('settings.meter.requests', s.requests), usd: usdText(s.estimated_usd) })
}

/** The consent sheet's kind line of the tasks of "Check understanding". */
export function practiceKindLine(repairs: number): string {
  return t('tutor.consent.kindPractice', { repairs: tn('tutor.consent.repairs', repairs) })
}

/** The consent sheet's kind line of a lesson draft, with its repair budget. */
export function draftKindLine(repairs: number): string {
  return repairs > 0 ? t('tutor.consent.kindDraft', { repairs: tn('tutor.consent.repairs', repairs) }) : t('tutor.consent.kindDraftNone')
}

/** The import preview line of a PDF. */
export function pdfLine(pages: number, size: string): string {
  return t('library.preview.pdf', { pages: tn('library.preview.pages', pages), size })
}

/** What a validated output says, as parts the view renders as plain text. */
export type OutputView =
  | { kind: 'question'; text: string }
  | { kind: 'hint'; level: string | null; text: string }
  | { kind: 'fields'; fields: { key: string; text: string }[] }

const HINT_LEVELS = ['attention', 'principle', 'example', 'solution']

function plain(v: unknown): string {
  if (v === null || v === undefined) return ''
  if (typeof v === 'string') return v
  if (typeof v === 'number' || typeof v === 'boolean') return String(v)
  if (Array.isArray(v)) return v.map(plain).filter(Boolean).join('; ')
  return JSON.stringify(v)
}

export function outputView(o: ValidatedOutput): OutputView {
  const p = (o.payload ?? {}) as Record<string, unknown>
  if (o.type === 'tutor_turn' && typeof p.question === 'string') return { kind: 'question', text: p.question }
  if (o.type === 'hint' && typeof p.text === 'string') {
    const level = typeof p.level === 'string' && HINT_LEVELS.includes(p.level) ? p.level : null
    return { kind: 'hint', level, text: p.text }
  }
  return { kind: 'fields', fields: Object.entries(p).map(([key, v]) => ({ key, text: plain(v) })) }
}

export function hintLevelLabel(level: string): string {
  return lookup(`tutor.reply.hintLevel.${level}`)
}

/** The reply as one plain line (stored as the message body). */
export function outputText(o: ValidatedOutput): string {
  const v = outputView(o)
  if (v.kind === 'question') return v.text
  if (v.kind === 'hint') return v.level ? `${hintLevelLabel(v.level)}: ${v.text}` : v.text
  return v.fields.map((f) => `${f.key}: ${f.text}`).join('\n')
}

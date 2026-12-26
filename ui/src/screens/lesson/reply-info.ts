// Rows of the Info popover under a finished model reply. The summary comes from the host or a
// file restored by another version: every field is checked before it is shown, so a missing or
// malformed value becomes "Not reported" (or is left out) and never reaches the screen as
// undefined, NaN or a made-up $0.
import type { ContextSummary } from '../../lib/bridge/chat'
import { usdText } from '../../lib/data/tutor-text'
import { formatNumber, t, tn } from '../../lib/i18n'

const unknown = () => t('lesson.actions.unknown')

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object'
}

function isCount(value: unknown): value is number {
  return typeof value === 'number' && Number.isInteger(value) && value >= 0
}

function modeText(mode: unknown): string {
  switch (mode) {
    case 'explain':
      return t('lesson.composer.explain')
    case 'guided':
      return t('lesson.composer.guided')
    case 'solo':
      return t('lesson.composer.solo')
    default:
      return unknown()
  }
}

function tokensText(input: unknown, output: unknown): string {
  if (!isCount(input) || !isCount(output)) return unknown()
  return t('lesson.actions.tokensValue', { input, output })
}

function costText(cost: unknown): string {
  if (!isRecord(cost) || typeof cost.kind !== 'string') return unknown()
  switch (cost.kind) {
    case 'local':
      return t('lesson.actions.costLocal')
    case 'estimated': {
      const usd = cost.usd
      // A price that is missing or not a real number is never shown as $0.
      if (typeof usd !== 'number' || !Number.isFinite(usd) || usd < 0) return unknown()
      return t('lesson.actions.costUsd', { usd: usdText(usd) })
    }
    // `unknown` has no estimate, `none` means no model was metered: neither is a $0 price.
    case 'unknown':
    case 'none':
    default:
      return unknown()
  }
}

function sentLines(s: Record<string, unknown>): string[] {
  const lines: string[] = []
  if (isCount(s.history_turns) && s.history_turns > 0) lines.push(tn('lesson.actions.sentTurns', s.history_turns))
  if (isCount(s.recap_turns) && s.recap_turns > 0) lines.push(tn('lesson.actions.sentRecap', s.recap_turns))
  if (s.scene === true) lines.push(t('lesson.actions.sentScene'))
  switch (s.attachment) {
    case 'scene':
      lines.push(t('lesson.actions.sentAttachment.scene'))
      break
    case 'note':
      lines.push(t('lesson.actions.sentAttachment.note'))
      break
    case 'excerpt':
      lines.push(t('lesson.actions.sentAttachment.excerpt'))
      break
  }
  if (typeof s.sent_chars === 'number' && Number.isFinite(s.sent_chars) && s.sent_chars >= 0) {
    lines.push(t('lesson.actions.sentChars', { n: formatNumber(s.sent_chars) }))
  }
  return lines
}

type Row = { key: string; label: string; values: string[] }

const words = (v: unknown): string => (typeof v === 'string' ? v.trim() : '')

/** What the tutor was told about the learner (D-116): nothing when nothing was. */
function learnerRows(learner: unknown): Row[] {
  if (!isRecord(learner)) return []
  const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : [])
  const missed = list(learner.missed).flatMap((m) => {
    const name = isRecord(m) ? words(m.name) : ''
    if (!name) return []
    const { answer, question, why } = m as Record<string, unknown>
    const said = words(answer) ? t('lesson.actions.missedValue', { name, answer: words(answer) }) : name
    return [[said, words(question), words(why)].filter(Boolean).join(' · ')]
  })
  const holds = list(learner.holds).flatMap((h) => words(h) || [])
  const rows: Row[] = []
  if (missed.length) rows.push({ key: 'missed', label: t('lesson.actions.missed'), values: missed })
  if (holds.length) rows.push({ key: 'holds', label: t('lesson.actions.holds'), values: holds })
  return rows
}

export function infoRows(summary: ContextSummary | null | undefined, label: string): Row[] {
  const s: Record<string, unknown> = isRecord(summary) ? (summary as Record<string, unknown>) : {}
  const who = typeof label === 'string' && label.trim() ? label.trim() : unknown()
  const rows: Row[] = [
    { key: 'model', label: t('lesson.actions.model'), values: [who] },
    { key: 'mode', label: t('lesson.actions.mode'), values: [modeText(s.mode)] },
    { key: 'tokens', label: t('lesson.actions.tokens'), values: [tokensText(s.input_tokens, s.output_tokens)] },
    { key: 'cost', label: t('lesson.actions.cost'), values: [costText(s.cost)] },
  ]
  const sent = sentLines(s)
  if (sent.length > 0) rows.push({ key: 'sent', label: t('lesson.actions.sent'), values: sent })
  return [...rows, ...learnerRows(s.learner)]
}

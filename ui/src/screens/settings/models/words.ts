// The words of the phrase and of the rows, from the facts of makers.ts.
import type { ProviderView } from '../../../lib/bridge/tutor'
import { shownModel } from '../../../lib/data/model-name'
import { planText, subscriptions } from '../../../lib/data/subscriptions.svelte'
import { kindName } from '../../../lib/data/tutor-text'
import { t } from '../../../lib/i18n'
import type { Card } from './detected.svelte'
import { MAKER_NAMES, serviceOf, type MakerId, type Phrase, type Row, type RowState } from './makers'

export function makerName(maker: MakerId): string {
  return maker === 'other' ? t('settings.makers.other') : MAKER_NAMES[maker]
}

/** The name of a row: the maker, or the learner's own name for a custom provider. */
export function rowName(row: Row): string {
  return row.maker ? makerName(row.maker) : row.providers[0].label
}

function phraseName({ row, provider }: Phrase): string {
  if (!row) return ''
  return row.startsWith('own:') ? provider!.label : makerName(row as MakerId)
}

export function phraseTitle(phrase: Phrase): string {
  const name = phraseName(phrase)
  switch (phrase.state) {
    case 'web':
    case 'offline':
      return t('settings.phrase.offline')
    case 'reading':
      return t('settings.phrase.reading')
    case 'unreadable':
      return t('settings.phrase.unreadable')
    case 'looking':
      return t('settings.phrase.looking')
    default:
      return t(`settings.phrase.${phrase.state}`, { name })
  }
}

export function modelOf(p: ProviderView): string {
  return shownModel(p.model, p.reported_model) || t('settings.models.defaultModel')
}

/** The plan of the subscription that answers, when the program names it. */
function planOf(p: ProviderView): string | null {
  return p.has_key ? null : planText(p.kind, subscriptions.of(p.kind)?.plan)
}

/** Which way the provider goes, its model and who pays. */
export function providerFacts(p: ProviderView): string[] {
  const model = modelOf(p)
  switch (p.kind) {
    case 'claude_cli':
    case 'codex_cli':
    case 'gemini_cli':
    case 'opencode_cli':
      return [kindName(p.kind), model, planOf(p) ?? t(`settings.detected.fact.${p.kind}`)]
    case 'ollama':
      return [kindName(p.kind), model, t('settings.detected.fact.ollama')]
    case 'custom_cli':
      return [t('settings.add.cli'), model]
  }
  const service = serviceOf(p.kind, p.endpoint)
  if (service === 'gemini') return [t('settings.add.gemini'), model, t('settings.makers.key')]
  if (service) return [t('settings.makers.key'), model, t('settings.makers.payg')]
  return [kindName(p.kind), model]
}

/** A found program that is not connected yet. */
export function cardFacts(card: Card): string[] {
  const where = card.kind === 'ollama' ? t('settings.makers.running') : t('settings.makers.onComputer', { program: kindName(card.kind) })
  return [where, t(`settings.detected.fact.${card.kind}`)]
}

export function rowFact(row: Row): string {
  const [first, ...more] = row.providers
  if (more.length) return t('settings.makers.connections', { count: row.providers.length })
  if (first) {
    const route = row.maker ? (first.kind.endsWith('_cli') || first.kind === 'ollama' ? kindName(first.kind) : t('settings.makers.key')) : kindName(first.kind)
    return t('settings.models.providerFact', { kind: route, model: modelOf(first) })
  }
  const card = row.card
  if (row.maker === 'ollama' && card?.status === 'ready' && card.models.length === 0) return t('settings.detected.noModels')
  if (card?.status === 'ready' && row.maker !== 'ollama') return t('settings.makers.onComputer', { program: kindName(card.kind) })
  return t(`settings.makers.fact.${row.maker!}`)
}

export function stateWord(state: RowState): string {
  return state === 'noKey' ? t('settings.models.noKey') : t(`settings.makers.state.${state}`)
}

// How an outcome looks and reads: always an icon and words, never the colour alone.
import { returnTail, type Other } from '../../lib/data/task-text'
import { dueText } from '../../lib/format'
import { t } from '../../lib/i18n'
import type { IconName } from '../../lib/icons/icons'
import type { Outcome } from './review.svelte'

export const OUTCOME_ICON: Record<Outcome, IconName> = {
  first: 'check',
  picked: 'list-checks',
  transfer: 'check-check',
  again: 'rotate-ccw',
}

export const outcomeLabel = (o: Outcome): string => t(`practice.outcome.${o}`)

/** "First try · in 9 days, 31 Dec": what an answer came to and when the item returns. */
export function resultLine(o: Outcome, dueUtc: number, now: Date, other: Other = null): string {
  return t('practice.reviews.result', { outcome: outcomeLabel(o), when: dueText(new Date(dueUtc), now), tail: returnTail(other) })
}

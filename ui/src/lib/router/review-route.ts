// The route of a review limited to one place: `review/<subject>` or `review/f-<folder id>`.
import { SUBJECTS, type Scope, type Subject } from '../bridge/places'

export const reviewTab = (scope: Scope): string => (scope.kind === 'subject' ? scope.subject : `f-${scope.folder_id}`)

export function scopeOf(tab: string | null | undefined): Scope | null {
  if (!tab) return null
  if (tab.startsWith('f-')) return tab.length > 2 && !tab.includes('/') ? { kind: 'folder', folder_id: tab.slice(2) } : null
  return (SUBJECTS as readonly string[]).includes(tab) ? { kind: 'subject', subject: tab as Subject } : null
}

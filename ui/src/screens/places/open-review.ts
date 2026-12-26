// "Review" and "Prepare" on a place page: the review screen with that scope; "Prepare" also
// takes cards ahead of their day.
import type { Scope } from '../../lib/bridge/places'
import { reviewTab } from '../../lib/router/review-route'
import { router } from '../../lib/router/router.svelte'

let ahead: string | null = null

export function openReview(scope: Scope, prepare = false) {
  ahead = prepare ? reviewTab(scope) : null
  router.go('review', reviewTab(scope))
}

/** Whether the review at this tab was opened to prepare. */
export const isAhead = (tab: string | null) => tab !== null && tab === ahead

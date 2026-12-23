// The model strip without its markup: the icon of each model, the model a key moves to, what is
// scrolled out of sight and where the chosen item has to stand.
import type { AREA_TABS } from '../../lib/router/routes'
import type { IconName } from '../../lib/ui'

export type ModelId = (typeof AREA_TABS.lab)[number]

export const MODEL_ICONS: Record<ModelId, IconName> = {
  sine: 'orbit',
  parabola: 'chart-spline',
  slope: 'ruler',
  harmonic: 'activity',
  ohm: 'circuit-board',
  'binary-search': 'search',
  'powers-of-two': 'layers-3',
  solids: 'box',
}

/** Index of the tab that `key` moves to from tab `i` of `count`, or null for any other key. */
export function stepTab(key: string, i: number, count: number): number | null {
  if (key === 'ArrowRight') return (i + 1) % count
  if (key === 'ArrowLeft') return (i + count - 1) % count
  if (key === 'Home') return 0
  if (key === 'End') return count - 1
  return null
}

/** Which ends of a sideways scroller hide more. A pixel of rounding does not count. */
export function hiddenEdges(scrollLeft: number, clientWidth: number, scrollWidth: number): { start: boolean; end: boolean } {
  return { start: scrollLeft > 1, end: scrollLeft + clientWidth < scrollWidth - 1 }
}

/** Scroll position that centres an item, kept inside what the scroller can reach. */
export function centredScroll(itemLeft: number, itemWidth: number, clientWidth: number, scrollWidth: number): number {
  return Math.max(0, Math.min(scrollWidth - clientWidth, itemLeft + itemWidth / 2 - clientWidth / 2))
}

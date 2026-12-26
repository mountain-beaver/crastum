// Analytical model of the solids lab (reference/DESIGN.md "Scene invariants"). The source of
// truth for every number on screen: the strip, the table and the drawing all read these
// functions, and camera rotation never touches them.
import { formatNumber } from '../../lib/i18n'

export type SolidKind = 'cylinder' | 'cone'

export interface Dims {
  solid: SolidKind
  /** Base radius in cm. */
  radius: number
  /** Height in cm. */
  height: number
  /** Slice position above the base as a percentage of the height, 0..100. */
  slice: number
}

const fraction = (percent: number) => Math.min(1, Math.max(0, percent / 100))

/** Radius of the cross-section at `percent` of the height: r for a cylinder, r(1 − q) for a cone. */
export function sliceRadius(d: Dims, percent: number = d.slice): number {
  return d.solid === 'cone' ? d.radius * (1 - fraction(percent)) : d.radius
}

/** Cross-sectional area π ρ². */
export function sliceArea(d: Dims, percent: number = d.slice): number {
  return Math.PI * sliceRadius(d, percent) ** 2
}

/** Height of the slice above the base in cm. */
export function sliceHeight(d: Dims, percent: number = d.slice): number {
  return d.height * fraction(percent)
}

/** π r² h for a cylinder, π r² h / 3 for a cone. */
export function volume(d: Dims): number {
  return (Math.PI * d.radius ** 2 * d.height) / (d.solid === 'cone' ? 3 : 1)
}

/** Display form of a measurement: at most two decimals, no grouping, never "-0". */
export function fmt(n: number): string {
  return formatNumber(Math.abs(n) < 0.005 ? 0 : n, { maximumFractionDigits: 2, useGrouping: false })
}

export interface TableRow {
  slice: number
  height: number
  radius: number
  area: number
}

/** Rows for the data table: the fixed slice positions plus the current one, ascending and unique. */
export function tableRows(d: Dims, points: readonly number[]): { rows: TableRow[]; current: number } {
  const positions = [...new Set([...points, d.slice])].sort((a, b) => a - b)
  return {
    rows: positions.map((p) => ({ slice: p, height: sliceHeight(d, p), radius: sliceRadius(d, p), area: sliceArea(d, p) })),
    current: positions.indexOf(d.slice),
  }
}

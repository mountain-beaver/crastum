// Where the name of a point goes so that names do not cover each other. Pure, pixels only.
export interface Name {
  x: number
  y: number
  text: string
}

export interface Placed {
  x: number
  y: number
  anchor: 'start' | 'middle' | 'end'
}

type Rect = readonly [left: number, top: number, right: number, bottom: number]

/** Half the height of a line of 14 px and the middle width of a letter in it. */
const HALF = 8
const LETTER = 8
const GAP = 13

function common(a: Rect, b: Rect): number {
  return Math.max(0, Math.min(a[2], b[2]) - Math.max(a[0], b[0])) * Math.max(0, Math.min(a[3], b[3]) - Math.max(a[1], b[1]))
}

/** For every name the first of right, left, below and above that is free, or the freest of them. */
export function placeNames(names: readonly Name[], marks: readonly { x: number; y: number }[], width: number): Placed[] {
  const taken: Rect[] = [...names, ...marks].map(({ x, y }) => [x - 6, y - 6, x + 6, y + 6])
  return names.map(({ x, y, text }) => {
    const long = text.length * LETTER
    const ways: { at: Placed; rect: Rect }[] = [
      { at: { x: x + GAP, y: y + 5, anchor: 'start' }, rect: [x + GAP, y - HALF, x + GAP + long, y + HALF] },
      { at: { x: x - GAP, y: y + 5, anchor: 'end' }, rect: [x - GAP - long, y - HALF, x - GAP, y + HALF] },
      { at: { x, y: y + 25, anchor: 'middle' }, rect: [x - long / 2, y + 20 - HALF, x + long / 2, y + 20 + HALF] },
      { at: { x, y: y - 14, anchor: 'middle' }, rect: [x - long / 2, y - 19 - HALF, x + long / 2, y - 19 + HALF] },
    ]
    const cost = ({ rect }: { rect: Rect }) =>
      taken.reduce((sum, other) => sum + common(rect, other), 0) + Math.max(0, -rect[0], rect[2] - width) * 2 * HALF
    const best = ways.reduce((a, b) => (cost(b) < cost(a) ? b : a))
    taken.push(best.rect)
    return best.at
  })
}

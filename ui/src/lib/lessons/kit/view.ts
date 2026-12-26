// Coordinates of a plot: world units to pixels and back, ticks, and the path of a function.
// Pure, no DOM.
export type Span = readonly [from: number, to: number]

export interface Box {
  left: number
  top: number
  width: number
  height: number
}

const STEPS = [1, 2, 5, 10]

/** Round tick values inside a range, about `count` of them. */
export function ticks([from, to]: Span, count: number): number[] {
  const raw = (to - from) / Math.max(1, count)
  const power = 10 ** Math.floor(Math.log10(raw))
  const step = power * (STEPS.find((s) => s * power >= raw) ?? 10)
  const out: number[] = []
  for (let i = Math.ceil(from / step - 1e-9); i * step <= to + step * 1e-9; i++) out.push(Number((i * step).toPrecision(12)))
  return out
}

/** The same range, widened around its middle so that one unit is `scale` pixels long over `size`. */
function widened([from, to]: Span, size: number, scale: number): Span {
  const half = size / scale / 2
  const middle = (from + to) / 2
  return [middle - half, middle + half]
}

export class View {
  readonly x: Span
  readonly y: Span
  readonly box: Box

  /** `equal`: one unit is as long on both axes (needed wherever an angle has a meaning). */
  constructor(x: Span, y: Span, box: Box, equal = false) {
    this.box = box
    if (equal) {
      const scale = Math.min(box.width / (x[1] - x[0]), box.height / (y[1] - y[0]))
      this.x = widened(x, box.width, scale)
      this.y = widened(y, box.height, scale)
    } else {
      this.x = x
      this.y = y
    }
  }

  sx = (x: number): number => this.box.left + ((x - this.x[0]) / (this.x[1] - this.x[0])) * this.box.width
  sy = (y: number): number => this.box.top + ((this.y[1] - y) / (this.y[1] - this.y[0])) * this.box.height
  ix = (px: number): number => this.x[0] + ((px - this.box.left) / this.box.width) * (this.x[1] - this.x[0])
  iy = (py: number): number => this.y[1] - ((py - this.box.top) / this.box.height) * (this.y[1] - this.y[0])

  /** The `d` of a function's graph over the view (or over `span`), one point every few pixels. */
  path(f: (x: number) => number, span: Span = this.x, every = 3): string {
    const from = Math.max(span[0], this.x[0])
    const to = Math.min(span[1], this.x[1])
    if (!(to > from)) return ''
    const n = Math.max(2, Math.ceil((this.sx(to) - this.sx(from)) / every))
    // Far outside the box a line only costs work: it is cut two heights away.
    const low = this.box.top - 2 * this.box.height
    const high = this.box.top + 3 * this.box.height
    let d = ''
    let open = false
    for (let i = 0; i <= n; i++) {
      const x = from + ((to - from) * i) / n
      const y = f(x)
      if (!Number.isFinite(y)) {
        open = false
        continue
      }
      d += `${open ? 'L' : 'M'}${this.sx(x).toFixed(1)} ${Math.min(high, Math.max(low, this.sy(y))).toFixed(1)}`
      open = true
    }
    return d
  }
}

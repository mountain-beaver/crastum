// The outline of a filled region between a curve and a level, or between two curves. Pure.
import type { View } from '../kit/view'

export function region(view: View, f: (x: number) => number, from: number, to: number, floor: (x: number) => number = () => 0): string {
  if (!(to > from)) return ''
  const steps = Math.max(2, Math.ceil((view.sx(to) - view.sx(from)) / 4))
  const xs = Array.from({ length: steps + 1 }, (_, i) => from + ((to - from) * i) / steps)
  const line = (g: (x: number) => number, at: readonly number[]) => at.map((x) => `${view.sx(x).toFixed(1)} ${view.sy(g(x)).toFixed(1)}`).join('L')
  return `M${line(f, xs)}L${line(floor, xs.slice().reverse())}Z`
}

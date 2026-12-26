// The window of the two maps, with a strip above for the numbers. On the map of counts one unit is
// as long on both axes, because angles are read there; the learned map may stretch to fill a stage.
import { View, type Box } from '../kit/view'
import { HIGH, WIDE } from './math'

export interface Frame {
  view: View
  /** A large stage: larger letters and more room above. */
  wide: boolean
}

/** How much longer a unit of one axis may be than of the other on a stretched map. */
const STRETCH = 2

export function frame(box: Box, extra: number, equal = true): Frame {
  const wide = box.width >= 500 && box.height >= 520
  // The learned map has two lines of words above it, one under the other, on a phone as well.
  const head = wide ? 112 : equal ? 56 : 72
  const foot = wide ? 56 : 32
  const side = wide ? 40 : 16
  const height = Math.max(1, box.height - extra - head - foot)
  let x = Math.max(4, (box.width - 2 * side) / WIDE)
  let y = Math.max(4, height / HIGH)
  const least = Math.min(x, y)
  x = Math.min(x, equal ? least : least * STRETCH)
  y = Math.min(y, equal ? least : least * STRETCH)
  const view = new View([0, WIDE], [0, HIGH], {
    left: (box.width - x * WIDE) / 2,
    top: head + (height - y * HIGH) / 2,
    width: x * WIDE,
    height: y * HIGH,
  })
  return { view, wide }
}

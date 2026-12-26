// The room of a small diagram: it is drawn in its own units and scaled up to the stage, so words
// only ever grow. Pure.
import type { Box } from '../kit/view'

export interface Stage {
  scale: number
  /** The middle of the drawing in its own units. */
  cx: number
  cy: number
  /** Rows stand farther apart on a tall stage. */
  gap: number
}

export function stageOf(box: Box, width = 360, height = 158): Stage {
  const scale = Math.max(0.6, Math.min(2.1, box.width / width, box.height / height))
  const tall = box.height / scale
  return { scale, cx: box.width / scale / 2, cy: tall / 2, gap: Math.max(0.92, Math.min(1.8, tall / height)) }
}

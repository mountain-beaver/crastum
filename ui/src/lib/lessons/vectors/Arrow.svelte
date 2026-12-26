<script lang="ts">
  // One step on the plane: from a place, so far right and so far up, with its name beside it.
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import type { Tone } from '../kit/tone'
  import type { View } from '../kit/view'
  import { add, ZERO, type Vec } from './plane'

  interface Props {
    view: View
    from?: Vec
    step: Vec
    tone?: Tone
    width?: number
    dashed?: boolean
    faint?: boolean
    /** A handle sits on the tip: the head stops in front of it. */
    held?: boolean
    label?: string
    /** Which side of the arrow the name is on, looking along it: 1 left, -1 right. */
    side?: 1 | -1
    /** How far along the arrow the name is. */
    along?: number
  }

  let { view, from = ZERO, step, tone = 'ink', width = 4, dashed = false, faint = false, held = false, label, side = 1, along = 0.5 }: Props = $props()

  const shape = $derived.by(() => {
    const to = add(from, step)
    const [x0, y0, x1, y1] = [view.sx(from[0]), view.sy(from[1]), view.sx(to[0]), view.sy(to[1])]
    const length = Math.hypot(x1 - x0, y1 - y0)
    if (length < 4) return null
    const [ux, uy] = [(x1 - x0) / length, (y1 - y0) / length]
    const cut = held ? Math.min(12, length / 2) : 0
    // Left of the way on screen, where y grows downwards.
    const [nx, ny] = [uy * side, -ux * side]
    return {
      d: `M${x0} ${y0}L${x1 - ux * cut} ${y1 - uy * cut}`,
      short: length < 30,
      x: x0 + (x1 - x0) * along + nx * 12,
      y: y0 + (y1 - y0) * along + ny * 14 + 5,
      anchor: nx > 0.45 ? ('start' as const) : nx < -0.45 ? ('end' as const) : ('middle' as const),
    }
  })
</script>

{#if shape}
  <Line d={shape.d} {tone} width={shape.short ? width * 0.7 : width} {dashed} {faint} arrow />
  {#if label}
    <Label x={shape.x} y={shape.y} text={label} {tone} anchor={shape.anchor} within={view.box.width} />
  {/if}
{/if}

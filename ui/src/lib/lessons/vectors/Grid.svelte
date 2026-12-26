<script lang="ts">
  // The squared paper of the plane. `i` and `j` are where the two unit steps go: left alone they give
  // the paper at rest, moved they give the same paper after the move (lines stay straight and even).
  import type { View } from '../kit/view'
  import type { Vec } from './plane'

  interface Props {
    view: View
    i?: Vec
    j?: Vec
    /** Units between lines. */
    step?: number
    /** The paper after a move: drawn stronger than the one at rest. */
    moved?: boolean
  }

  let { view, i = [1, 0], j = [0, 1], step = 1, moved = false }: Props = $props()
  /** Lines on each side of the origin: enough for the widest window and a strongly shrunk paper. */
  const MANY = 40

  const at = (x: number, y: number) => `${view.sx(x * i[0] + y * j[0]).toFixed(1)} ${view.sy(x * i[1] + y * j[1]).toFixed(1)}`
  const lines = $derived.by(() => {
    const far = MANY * step
    let d = ''
    for (let n = -MANY; n <= MANY; n++) {
      if (n === 0) continue
      const k = n * step
      d += `M${at(k, -far)}L${at(k, far)}M${at(-far, k)}L${at(far, k)}`
    }
    return d
  })
  const axes = $derived(`M${at(0, -MANY * step)}L${at(0, MANY * step)}M${at(-MANY * step, 0)}L${at(MANY * step, 0)}`)
</script>

<g class:moved aria-hidden="true">
  <path class="hair" d={lines} />
  <path class="axis" d={axes} />
</g>

<style>
  path {
    fill: none;
  }

  .hair {
    stroke: var(--line);
  }

  .axis {
    stroke: var(--line-strong);
    stroke-width: 1.5;
  }

  .moved .hair {
    stroke: var(--line-strong);
  }

  .moved .axis {
    stroke: var(--text-muted);
  }
</style>

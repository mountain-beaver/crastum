<script lang="ts">
  // A figure on the plane, carried along by a matrix.
  import type { View } from '../kit/view'
  import { apply, IDENTITY, type Matrix, type Vec } from '../vectors/plane'

  interface Props {
    view: View
    points: readonly Vec[]
    m?: Matrix
    /** Only the outline, dashed: a place to be reached or left behind. */
    ghost?: boolean
    tone?: 'ink' | 3
  }

  let { view, points, m = IDENTITY, ghost = false, tone = 'ink' }: Props = $props()
  const d = $derived(
    points
      .map((p, n) => {
        const [x, y] = apply(m, p)
        return `${n ? 'L' : 'M'}${view.sx(x).toFixed(1)} ${view.sy(y).toFixed(1)}`
      })
      .join('') + 'Z',
  )
</script>

<path class="tone-{tone}" class:ghost {d} aria-hidden="true" />

<style>
  path {
    fill: var(--tone);
    fill-opacity: 0.16;
    stroke: var(--tone);
    stroke-width: 1.75;
    stroke-linejoin: round;
  }

  .ghost {
    fill: none;
    stroke-dasharray: 4 5;
  }
</style>

<script lang="ts">
  // Data points and, when a line or curve is given, the miss of each as a vertical segment.
  // Shared by the lessons about fitting.
  import '../kit/kit.css'
  import type { Tone } from '../kit/tone'
  import type { View } from '../kit/view'
  import type { Point } from './math'

  interface Props {
    view: View
    points: readonly Point[]
    tone?: Tone
    r?: number
    /** Rings instead of discs: points of another kind. */
    hollow?: boolean
    /** The model: its misses are drawn. */
    model?: (x: number) => number
    missTone?: Tone
  }

  let { view, points, tone = 'ink', r = 5, hollow = false, model, missTone = 1 }: Props = $props()

  /** A wild model misses by miles: the segment is cut far outside the drawing. */
  const clamp = (py: number) => Math.max(-view.box.height, Math.min(3 * view.box.height, py))
</script>

<g aria-hidden="true">
  {#if model}
    <path class="miss tone-{missTone}" d={points.map(([x, y]) => `M${view.sx(x)} ${view.sy(y)}V${clamp(view.sy(model(x)))}`).join('')} />
  {/if}
  {#each points as [x, y], i (i)}
    <circle class="tone-{tone}" class:hollow cx={view.sx(x)} cy={view.sy(y)} {r} />
  {/each}
</g>

<style>
  .miss {
    fill: none;
    stroke: var(--tone);
    stroke-width: 3;
    stroke-linecap: round;
  }

  circle {
    fill: var(--tone);
    stroke: var(--surface-sunken);
    stroke-width: 1.5;
  }

  .hollow {
    fill: var(--surface-sunken);
    stroke: var(--tone);
    stroke-width: 2;
  }
</style>

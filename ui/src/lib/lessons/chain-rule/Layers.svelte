<script lang="ts">
  // Ten equal layers: how long the step is after each of them.
  import { short } from '../kit/format'
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import type { Box } from '../kit/view'
  import { after, LAYERS } from './math'
  import type { ChainModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ChainModel; words: Words } = $props()

  function layout(box: Box) {
    const top = box.height < 340 ? 70 : 128
    const bottom = box.height - 40
    const side = box.width < 480 ? 12 : 40
    const column = (box.width - 2 * side) / (LAYERS + 1)
    // The longest bar fills the room; below 1 the first one is the longest.
    const unit = Math.max(1, bottom - top - 22) / Math.max(1, model.arrives)
    return { bottom, column, unit, x: (k: number) => side + column * (k + 0.5) }
  }
  const written = (v: number) => short(v, v < 0.1 ? 3 : 2)
</script>

<Plot label={words.stack} controls>
  {#snippet children(box)}
    {@const { bottom, column, unit, x } = layout(box)}
    <path class="floor" d="M0 {bottom}H{box.width}" />
    {#each { length: LAYERS + 1 }, k (k)}
      {@const h = Math.max(1.5, after(model.w, k) * unit)}
      {@const w = Math.max(6, column * 0.66)}
      <rect class="tone-{k === 0 ? 1 : k === LAYERS ? 3 : 2}" x={x(k) - w / 2} y={bottom - h} width={w} height={h} rx="2" />
      <text class="count" x={x(k)} y={bottom + 18} aria-hidden="true">{short(k)}</text>
    {/each}
    <path class="start" d="M0 {bottom - unit}H{box.width}" />
    <Label x={x(0)} y={bottom - unit - 8} text="1" tone={1} />
    {#if model.arrives < 0.97 || model.arrives > 1.03}
      <Label x={x(LAYERS)} y={bottom - Math.max(1.5, model.arrives * unit) - 8} text={written(model.arrives)} tone={3} within={box.width} />
    {/if}
    <Label x={box.width / 2} y={bottom + 34} text={words.passed} quiet />
  {/snippet}
</Plot>

<style>
  .floor {
    fill: none;
    stroke: var(--line-strong);
    stroke-width: 1.5;
  }

  .start {
    fill: none;
    stroke: var(--link-1);
    stroke-width: 1.5;
    stroke-dasharray: 3 6;
    opacity: 0.7;
  }

  rect {
    fill: var(--tone);
  }

  .count {
    fill: var(--text-muted);
    font-size: 12px;
    text-anchor: middle;
    font-variant-numeric: tabular-nums;
  }
</style>

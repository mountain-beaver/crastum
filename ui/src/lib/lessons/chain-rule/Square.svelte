<script lang="ts">
  // The square of the opening: the side grows with time, and the new area is two strips and a corner.
  import { short } from '../kit/format'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import type { Box } from '../kit/view'
  import { GROWTH, SIDE, sideAt, TICK } from './math'
  import type { ChainModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ChainModel; words: Words } = $props()
  const t = $derived(model.time.value)
  const grown = $derived(t >= TICK - 1e-9)

  function layout(box: Box) {
    const top = box.height < 340 ? 64 : 120
    const foot = 34
    // Room for "5 cm" on the left and for the strip's sum on the right.
    const side = Math.max(60, Math.min(box.width - 190, box.height - top - foot - 26))
    const cm = side / sideAt(TICK)
    const x = (box.width - side) / 2 - 20
    const y = top + 26 + side + Math.max(0, box.height - top - foot - 26 - side) / 2
    return { x, y, cm }
  }
</script>

<Plot label={words.square}>
  {#snippet children(box)}
    {@const { x, y, cm } = layout(box)}
    {@const old = SIDE * cm}
    {@const all = sideAt(t) * cm}
    {@const d = all - old}
    <rect class="old" x={x} y={y - old} width={old} height={old} />
    {#if d > 0.5}
      <rect class="strip" x={x} y={y - all} width={old} height={d} />
      <rect class="strip" x={x + old} y={y - old} width={d} height={old} />
      <rect class="corner" x={x + old} y={y - all} width={d} height={d} />
    {/if}
    <Label x={x + old / 2} y={y + 22} text={words.cm(short(SIDE))} tone={2} />
    <Label x={x - 10} y={y - old / 2 + 5} text={words.cm(short(SIDE))} tone={2} anchor="end" />
    {#if grown}
      <Label x={x + old / 2} y={y - all - 10} text="{short(SIDE)} · {short(GROWTH * TICK, 2)} = {short(SIDE * GROWTH * TICK, 2)}" tone={3} />
      <Label x={x + all + 10} y={y - old / 2 + 5} text="{short(SIDE)} · {short(GROWTH * TICK, 2)} = {short(SIDE * GROWTH * TICK, 2)}" tone={3} anchor="start" within={box.width} />
      <Label x={x + all + 10} y={y - all + 6} text={short((GROWTH * TICK) ** 2, 2)} anchor="start" within={box.width} quiet />
    {:else}
      <Line d="M{x + old / 2} {y - all - 4}v-22" tone={2} width={2.5} arrow />
      <Line d="M{x + all + 4} {y - old / 2}h22" tone={2} width={2.5} arrow />
      <Label x={x + old / 2} y={y - all - 34} text={words.growing} tone={2} within={box.width} />
    {/if}
  {/snippet}
</Plot>

<style>
  rect {
    stroke: var(--surface-sunken);
    stroke-width: 1.5;
  }

  .old {
    fill: var(--link-2);
    fill-opacity: 0.2;
    stroke: var(--link-2);
    stroke-width: 2;
  }

  .strip {
    fill: var(--link-3);
    fill-opacity: 0.65;
  }

  .corner {
    fill: var(--text-strong);
    fill-opacity: 0.55;
  }
</style>

<script lang="ts">
  // Two programs as areas with the same height n: a strip that stays 100 wide, and a square.
  // The drawing steps back as the list grows, and the strip fades to a sliver.
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import type { Box } from '../kit/view'
  import './cells.css'
  import { isCompact } from './math'
  import type { ComplexityModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ComplexityModel; words: Words } = $props()
  const STRIP = 100

  function place(box: Box, n: number) {
    const head = isCompact(box) ? 92 : 170
    const width = box.width - 40
    const height = box.height - head - 8
    /** Pixels of one unit: the square and the strip must both fit. */
    const unit = Math.min(width / Math.max(n, STRIP), height / n)
    const left = (box.width - Math.max(n, STRIP) * unit) / 2
    return { head, unit, left, side: n * unit, strip: Math.max(1.5, STRIP * unit) }
  }
</script>

<Plot label={words.fadeLabel} controls>
  {#snippet children(box)}
    {@const p = place(box, model.long)}
    <!-- The narrower of the two lies on top, so that both are seen. -->
    {#if model.long > STRIP}
      <rect class="cx-work" x={p.left} y={p.head} width={p.side} height={p.side} />
      <rect class="strip" x={p.left} y={p.head} width={p.strip} height={p.side} />
    {:else}
      <rect class="strip" x={p.left} y={p.head} width={p.strip} height={p.side} />
      <rect class="cx-work" x={p.left} y={p.head} width={p.side} height={p.side} />
    {/if}
    <Label x={p.left} y={p.head - 10} text="100n" tone={3} anchor="start" within={box.width} />
    <Label x={p.left + Math.max(p.side, 84)} y={p.head - 10} text="n²" tone={2} anchor="end" within={box.width} />
  {/snippet}
</Plot>

<style>
  .strip {
    fill: var(--link-3);
    fill-opacity: 0.45;
    stroke: var(--link-3);
    stroke-width: 2;
  }
</style>

<script lang="ts">
  // Merge sort: the mixed row on top, then one row for every round. A bar in a round is one move
  // of one name; rows still to come are only marked.
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import type { Box } from '../kit/view'
  import './cells.css'
  import { isCompact, merged, mixed } from './math'
  import type { ComplexityModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ComplexityModel; words: Words } = $props()
  const values = $derived(mixed(model.size))

  function place(box: Box, n: number, k: number) {
    const width = Math.min(box.width - 60, 620)
    const left = (box.width - width) / 2 + 8
    const head = isCompact(box) ? 66 : 150
    const gap = Math.min(92, (box.height - head - 4) / (k + 1))
    /** Room between runs, so that each of them is seen as one. */
    const between = width / n / 2
    return { left, head, gap, width, between, h: gap - 8 }
  }
</script>

<Plot label={words.sortLabel} controls>
  {#snippet children(box)}
    {@const n = model.size}
    {@const p = place(box, n, model.k)}
    {#each { length: model.k + 1 } as _, row (row)}
      {@const run = 2 ** row}
      {@const step = (p.width - (Math.ceil(n / run) - 1) * p.between) / n}
      {@const y = p.head + row * p.gap}
      {#if row <= model.round}
        {#each merged(values, row) as v, i (i)}
          {@const h = 3 + ((p.h - 3) * v) / (n - 1)}
          <rect class={row === 0 ? 'cx-name' : 'cx-work'} x={p.left + i * step + Math.floor(i / run) * p.between + step * 0.12} y={y + p.h - h} width={step * 0.76} height={h} />
        {/each}
      {:else}
        <path class="later" d="M{p.left} {y + p.h}h{p.width}" />
      {/if}
      <Label x={p.left - 12} y={y + p.h} text={String(row)} anchor="end" quiet />
    {/each}
  {/snippet}
</Plot>

<style>
  .later {
    fill: none;
    stroke: var(--line-strong);
    stroke-dasharray: 2 5;
  }
</style>

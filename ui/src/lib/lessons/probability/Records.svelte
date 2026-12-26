<script lang="ts">
  // The opening: two records of 40 tosses. After the guess the longest stretches are marked.
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import type { Box } from '../kit/view'
  import { FROM_COIN, INVENTED, longestRun } from './math'
  import type { ChanceModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ChanceModel; words: Words } = $props()

  const RECORDS = [INVENTED, FROM_COIN]
  const TITLE = 24

  function layout(box: Box) {
    // A tall stage takes ten tosses in a line, twice as large; a low one twenty.
    const perLine = box.height > box.width ? 10 : 20
    const lines = INVENTED.length / perLine
    const cell = Math.max(10, Math.min(56, (box.width - 24) / perLine, (box.height - 3 * TITLE - 40) / (2 * lines + 1.4)))
    const block = TITLE + lines * cell
    const gap = Math.max(14, Math.min(40, cell))
    const height = 2 * block + gap + 36
    return { perLine, cell, block, gap, left: (box.width - perLine * cell) / 2, top: Math.max(8, (box.height - height) / 2) }
  }

  const spoken = (n: number, record: readonly boolean[]) => `${words.record(n)}: ${record.map((h) => (h ? words.heads : words.tails)).join(', ')}`
</script>

<Plot label={words.records}>
  {#snippet children(box)}
    {@const l = layout(box)}
    {#each RECORDS as record, r (r)}
      {@const y = l.top + r * (l.block + l.gap)}
      {@const run = longestRun(record)}
      <g role="img" aria-label={spoken(r + 1, record)}>
        <text class="title" x={l.left} y={y + 14} aria-hidden="true">{words.record(r + 1)}</text>
        {#if model.revealed}
          <text class="verdict" x={l.left + l.perLine * l.cell} y={y + 14} text-anchor="end" aria-hidden="true">
            {r === 0 ? words.invented : words.fromCoin}, {words.longest(run.length)}
          </text>
        {/if}
        {#each record as heads, i (i)}
          {@const cx = l.left + (i % l.perLine) * l.cell + l.cell / 2}
          {@const cy = y + TITLE + Math.floor(i / l.perLine) * l.cell + l.cell / 2}
          {#if model.revealed && i >= run.from && i < run.from + run.length}
            <rect class="run" x={cx - l.cell / 2} y={cy - l.cell / 2} width={l.cell} height={l.cell} />
          {/if}
          <circle class:heads {cx} {cy} r={l.cell * 0.34} />
        {/each}
      </g>
    {/each}
    {@const foot = l.top + 2 * l.block + l.gap + 26}
    <g aria-hidden="true">
      <circle class="heads" cx={box.width / 2 - 66} cy={foot - 4} r="6" />
      <Label x={box.width / 2 - 54} y={foot} text={words.heads} anchor="start" quiet />
      <circle cx={box.width / 2 + 24} cy={foot - 4} r="6" />
      <Label x={box.width / 2 + 36} y={foot} text={words.tails} anchor="start" quiet />
    </g>
  {/snippet}
</Plot>

<style>
  .title {
    fill: var(--text-strong);
    font-size: 14px;
    font-weight: var(--weight-medium);
  }

  .verdict {
    fill: var(--text-muted);
    font-size: 13px;
  }

  circle {
    fill: none;
    stroke: var(--link-1);
    stroke-width: 1.5;
  }

  circle.heads {
    fill: var(--link-1);
  }

  .run {
    fill: var(--text-strong);
    opacity: 0.16;
  }
</style>

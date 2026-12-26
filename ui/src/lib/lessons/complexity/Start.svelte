<script lang="ts">
  // The opening: the work for 1000 names as a square. After the guess the list is twice as long,
  // and the old square fits into the new one four times.
  import { mix } from '../kit/motion.svelte'
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import './cells.css'
  import { squareArea } from './math'
  import type { ComplexityModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ComplexityModel; words: Words } = $props()
  const QUARTERS = [[0, 0], [1, 0], [0, 1], [1, 1]] as const
  const grown = $derived(model.grown.value)
</script>

<Plot label={words.startLabel}>
  {#snippet children(box)}
    {@const area = squareArea(box)}
    {@const half = area.size / 2}
    {@const x = (box.width - area.size) / 2 + mix(half / 2, 0, grown)}
    {@const y = area.top + mix(half / 2, 0, grown)}
    {#each QUARTERS as [i, j] (`${i}${j}`)}
      {#if (i === 0 && j === 0) || grown > 0}
        <g opacity={i === 0 && j === 0 ? 1 : grown}>
          <rect class="cx-work" x={x + i * half + 2} y={y + j * half + 2} width={half - 4} height={half - 4} rx="6" />
          <text class="second" x={x + i * half + half / 2} y={y + j * half + half / 2} font-size={Math.max(20, half * 0.16)}>{words.second}</text>
        </g>
      {/if}
    {/each}
    <Label x={x + mix(half / 2, half, grown)} y={y - 10} text={words.names(grown > 0.5 ? 2000 : 1000)} tone={1} within={box.width} />
  {/snippet}
</Plot>

<style>
  .second {
    fill: var(--text-strong);
    stroke: var(--surface-sunken);
    stroke-width: 5;
    stroke-linejoin: round;
    paint-order: stroke;
    font-weight: var(--weight-medium);
    text-anchor: middle;
    dominant-baseline: central;
  }
</style>

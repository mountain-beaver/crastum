<script lang="ts">
  // The two columns are held by hand and the whole plane follows. In the last section the unit
  // square shows what happens to areas.
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import Readout from '../kit/Readout.svelte'
  import { short } from '../kit/format'
  import Arrow from '../vectors/Arrow.svelte'
  import Grid from '../vectors/Grid.svelte'
  import { pair } from '../vectors/pair'
  import { planeView } from '../vectors/plane'
  import Figure from './Figure.svelte'
  import { FIGURE, SQUARE } from './math'
  import Matrix from './Matrix.svelte'
  import { COLUMN_X, type MatrixModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: MatrixModel; words: Words } = $props()
  const m = $derived(model.held)
  const areas = $derived(model.scene === 'area')
  const note = $derived(model.area === 0 ? words.flat : model.area < 0 ? words.flipped : '')
  const columns = $derived([
    { key: 'i' as const, at: m.i, tone: 1 as const, label: words.tipOne },
    { key: 'j' as const, at: m.j, tone: 2 as const, label: words.tipTwo },
  ])
</script>

<Plot label={areas ? words.areas : words.columns}>
  {#snippet children(box)}
    {@const v = planeView(box, [-3.4, 3.4], [-2.4, 3.6])}
    <Grid view={v} />
    <Grid view={v} i={m.i} j={m.j} moved />
    {#if areas}
      <Figure view={v} points={SQUARE} ghost />
      <Figure view={v} points={SQUARE} {m} tone={3} />
      {#if note}<Label x={v.sx(0) + 14} y={v.sy(0) + 26} text={note} tone={3} anchor="start" within={box.width} />{/if}
    {:else}
      <Figure view={v} points={FIGURE} ghost />
      <Figure view={v} points={FIGURE} {m} />
    {/if}
    {#each columns as column (column.key)}
      <Arrow view={v} step={column.at} tone={column.tone} held />
    {/each}
    {#each columns as column (column.key)}
      <Handle
        view={v}
        x={column.at[0]}
        y={column.at[1]}
        tone={column.tone}
        label={column.label}
        value={column.at[0]}
        min={COLUMN_X[0]}
        max={COLUMN_X[1]}
        text={pair(column.at)}
        axis="both"
        fresh={!model.touched}
        onmove={(x, y) => model.set(column.key, [x, y])}
        onnudge={(dx, dy) => model.set(column.key, [column.at[0] + dx * 0.5, column.at[1] + dy * 0.5])}
      />
    {/each}
  {/snippet}
</Plot>
<Matrix {m} label={words.move} />
{#if areas}
  <Readout label={words.area} value={short(model.area, 2)} tone={3} at="calc(100% - 108px)" />
{/if}

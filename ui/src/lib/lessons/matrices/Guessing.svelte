<script lang="ts">
  // The opening: two landing places are given, the learner says where a third point will go.
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import Arrow from '../vectors/Arrow.svelte'
  import Grid from '../vectors/Grid.svelte'
  import { pair } from '../vectors/pair'
  import { apply, planeView, same } from '../vectors/plane'
  import { POINT, PUZZLE } from './math'
  import type { MatrixModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: MatrixModel; words: Words } = $props()
  const m = $derived(model.opening)
  const point = $derived(apply(m, POINT))
  const settled = $derived(model.motion.value === 1)
</script>

<Plot label={words.guessing}>
  {#snippet children(box)}
    {@const v = planeView(box, [-3.4, 4.8], [-1.4, 4.4])}
    <Grid view={v} />
    <Grid view={v} i={m.i} j={m.j} moved />
    {#if !model.guessed}
      <Arrow view={v} step={PUZZLE.i} tone={1} width={2.5} dashed />
      <Arrow view={v} step={PUZZLE.j} tone={2} width={2.5} dashed />
    {/if}
    <Arrow view={v} step={m.i} tone={1} />
    <Arrow view={v} step={m.j} tone={2} />
    <circle class="point" aria-hidden="true" cx={v.sx(point[0])} cy={v.sy(point[1])} r="7" />
    {#if !model.guessed}
      <Label x={v.sx(POINT[0]) + 26} y={v.sy(POINT[1]) - 14} text="{words.point} {pair(POINT)}" tone={3} anchor="start" within={box.width} />
    {:else if settled}
      <Label x={v.sx(point[0]) + 14} y={v.sy(point[1]) - 8} text={pair(point)} tone={3} anchor="start" within={box.width} />
    {/if}
    {#if !model.guessed}
      <Handle
        view={v}
        x={model.spot[0]}
        y={model.spot[1]}
        tone="ink"
        label={words.guess}
        value={model.spot[0]}
        min={-3}
        max={5}
        text={pair(model.spot)}
        axis="both"
        fresh={!model.touched}
        onmove={(x, y) => model.point([x, y])}
        onnudge={(dx, dy) => model.point([model.spot[0] + dx * 0.5, model.spot[1] + dy * 0.5])}
      />
    {:else if !same(model.spot, apply(PUZZLE, POINT))}
      <circle class="mine" aria-hidden="true" cx={v.sx(model.spot[0])} cy={v.sy(model.spot[1])} r="8" />
      <Label x={v.sx(model.spot[0]) + 14} y={v.sy(model.spot[1]) + 20} text={words.spot} anchor="start" within={box.width} quiet />
    {/if}
  {/snippet}
</Plot>

<style>
  .point {
    fill: var(--link-3);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }

  .mine {
    fill: none;
    stroke: var(--text-strong);
    stroke-width: 2.5;
  }
</style>

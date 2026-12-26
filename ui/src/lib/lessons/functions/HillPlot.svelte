<script lang="ts">
  // The hill: the opening, where the rule changes by itself, and the record of answers the learner
  // fills by leading an input along the axis.
  import Axes from '../kit/Axes.svelte'
  import { short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View } from '../kit/view'
  import { HILL_X, HILL_Y, hill, SOUGHT } from './math'
  import { X_MAX, type FunctionModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: FunctionModel; words: Words } = $props()
  const feeding = $derived(model.scene === 'record')
  const y = $derived(hill(model.x))
  const moved = $derived((x: number) => hill(x - 2 * model.moved.value))
</script>

<Plot label={words.hillPlot} controls>
  {#snippet children(box)}
    {@const v = new View(HILL_X, HILL_Y, box)}
    <Axes view={v} x="x" clear={feeding ? v.sx(model.x) : undefined} />
    {#if feeding}
      {@const px = v.sx(model.x)}
      {@const py = v.sy(y)}
      <Line d="M{v.sx(HILL_X[0])} {v.sy(SOUGHT)}H{box.width}" width={1.5} dashed faint />
      <Label x={box.width - 14} y={v.sy(SOUGHT) - 8} text={words.answer} anchor="end" quiet />
      <Line d={v.path(hill, model.seen)} tone={3} width={3.5} />
      <Line d="M{v.sx(0)} {py}H{px}" tone={2} width={2} dashed />
      <Line d="M{px} {v.sy(0)}V{py}" tone={2} width={3} />
      {#each model.found as input (input)}
        <circle class="found" cx={v.sx(input)} cy={v.sy(SOUGHT)} r="8" />
      {/each}
      <circle class="out" cx={px} cy={py} r="7" />
      <Handle
        view={v}
        x={model.x}
        y={0}
        tone={1}
        label={words.handleInput}
        value={model.x}
        min={-X_MAX}
        max={X_MAX}
        text={words.saidRecord(short(model.x), short(y))}
        fresh={!model.touched}
        onmove={(x) => model.feed(x)}
        onnudge={(dx, dy) => model.feed(model.x + (dx || dy) * 0.1)}
        onrelease={() => model.keep()}
      />
      <Label x={px} y={v.sy(0) + (y < 0 ? -22 : 34)} text="x = {short(model.x)}" tone={1} within={box.width} />
    {:else}
      {#if model.guessed}
        <Line d={v.path(hill)} width={2} dashed faint />
      {/if}
      <Line d={v.path(moved)} tone={3} width={3.5} />
      {#if model.moved.value > 0.9}
        <Label x={v.sx(0) - 12} y={v.sy(4) - 12} text="f(x)" anchor="end" quiet />
        <Label x={v.sx(2) + 12} y={v.sy(4) - 12} text="f(x − 2)" tone={3} anchor="start" within={box.width} />
      {:else if !model.guessed}
        <Label x={v.sx(1.7) + 12} y={v.sy(hill(1.7))} text="f(x)" tone={3} anchor="start" within={box.width} />
      {/if}
    {/if}
  {/snippet}
</Plot>

<style>
  .out {
    fill: var(--link-2);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }

  .found {
    fill: var(--surface-sunken);
    stroke: var(--link-3);
    stroke-width: 3;
  }
</style>

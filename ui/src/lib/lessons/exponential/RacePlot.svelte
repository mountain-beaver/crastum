<script lang="ts">
  // Doubling against a straight line. The window grows with the larger of the two.
  import Axes from '../kit/Axes.svelte'
  import { short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View } from '../kit/view'
  import { doubled } from './math'
  import { RACE_DAYS, type ExponentialModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ExponentialModel; words: Words } = $props()
  const day = $derived(model.race)
  const line = $derived(model.gain * day)
  const value = $derived(doubled(day))
  /** Room above for the two numbers. */
  const top = $derived(Math.max(20, value, line) * 1.45)
</script>

<Plot label={words.racePlot} controls>
  {#snippet children(box)}
    {@const v = new View([-0.9, RACE_DAYS + 2.8], [-top * 0.09, top], box)}
    <Axes view={v} x={words.days} numbers="x" grid={false} />
    {@const days = Array.from({ length: day + 1 }, (_, i) => i)}
    <Line d={v.path((x) => model.gain * x, [0, day])} tone={2} width={3} />
    <Line d={v.path(doubled, [0, day])} tone={3} width={3.5} />
    {#each days as i (i)}
      <circle class="add" cx={v.sx(i)} cy={v.sy(model.gain * i)} r="3.5" />
      <circle class="twice" cx={v.sx(i)} cy={v.sy(doubled(i))} r="3.5" />
    {/each}
    <Line d="M{v.sx(day)} {v.sy(0)}V{v.sy(Math.max(value, line))}" width={1.5} dashed faint />
    <circle class="add" cx={v.sx(day)} cy={v.sy(line)} r="6" />
    <circle class="twice" cx={v.sx(day)} cy={v.sy(value)} r="6" />
    <Handle
      view={v}
      x={day}
      y={0}
      tone={1}
      label={words.handleDay}
      value={day}
      min={0}
      max={RACE_DAYS}
      text={words.saidRace(short(day), short(value), short(line))}
      fresh={!model.touched}
      onmove={(x) => model.run(x)}
      onnudge={(dx, dy) => model.run(day + (dx || dy))}
      onrelease={() => model.mark()}
    />
  {/snippet}
</Plot>

<style>
  circle {
    stroke: var(--surface-sunken);
    stroke-width: 1.5;
  }

  .add {
    fill: var(--link-2);
  }

  .twice {
    fill: var(--link-3);
  }
</style>

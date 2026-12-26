<script lang="ts">
  // One direction under the same move again and again: it leans to the strong line.
  import { num, short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import Readout from '../kit/Readout.svelte'
  import { Button } from '../../ui'
  import Arrow from '../vectors/Arrow.svelte'
  import Grid from '../vectors/Grid.svelte'
  import { planeView } from '../vectors/plane'
  import { direction, STRONG, towards } from './math'
  import { MOST, STEP, type EigenModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: EigenModel; words: Words } = $props()
  const LONG = 2.5
  const start = $derived(direction(model.from, 0, LONG))
  const now = $derived(direction(model.from, model.moved.value, LONG))
  const before = $derived(Array.from({ length: model.count }, (_, n) => direction(model.from, n, LONG)))

  function nudge(by: number) {
    if (Math.abs(by) > 100) model.begin(by < 0 ? 0 : 360 - STEP)
    else model.begin(model.from + by * STEP)
  }
</script>

<Plot label={words.repeating} controls>
  {#snippet children(box)}
    {@const v = planeView(box, [-3.4, 3.4], [-2.8, 3])}
    {@const end = towards(STRONG, 5)}
    <Grid view={v} />
    <Line d="M{v.sx(-end[0])} {v.sy(-end[1])}L{v.sx(end[0])} {v.sy(end[1])}" tone={3} width={2} dashed />
    <Label x={v.sx(-1.5) + 8} y={v.sy(-1.5) + 16} text={words.strong} tone={3} anchor="start" within={box.width} />
    {#each before as step, n (n)}
      <Arrow view={v} {step} tone={1} width={2} faint />
    {/each}
    {#if model.count > 0}<Arrow view={v} step={now} tone={2} />{/if}
    <Arrow view={v} step={start} tone={1} held={model.count === 0} />
    <Handle
      view={v}
      x={start[0]}
      y={start[1]}
      label={words.tipStart}
      value={model.from}
      min={0}
      max={360 - STEP}
      text={words.angle(num(model.from, 0))}
      axis="both"
      fresh={!model.touched}
      onmove={(x, y) => model.begin((Math.atan2(y, x) * 180) / Math.PI)}
      onnudge={(dx, dy) => nudge(dx || dy)}
    />
  {/snippet}
</Plot>
<Readout label={words.away} value={words.angle(short(model.off, model.off < 10 ? 1 : 0))} tone={3} />

<div class="model-controls veiled">
  <Button variant="primary" onclick={() => model.again()}>{model.count >= MOST ? words.restart : words.again}</Button>
  <p class="count" aria-hidden="true">{words.made(model.count)}</p>
</div>

<style>
  .count {
    color: var(--text-muted);
    font-size: var(--text-small);
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
</style>

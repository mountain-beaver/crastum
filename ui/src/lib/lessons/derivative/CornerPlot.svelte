<script lang="ts">
  // |x|: the line through two points jumps from -1 to 1 and never settles.
  import Axes from '../kit/Axes.svelte'
  import { short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box, type Span } from '../kit/view'
  import type { SlopeModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: SlopeModel; words: Words } = $props()
  /** The window shrinks towards the corner; the second point comes along. */
  const at = ([from, to]: Span): Span => [from / model.times, to / model.times]
  const c = $derived(model.c / model.times)
  const viewOf = (box: Box) => new View(at(model.graph.x), at(model.graph.y), box, true)
  const line = (v: View, slope: number) => `M${v.sx(v.x[0])} ${v.sy(slope * v.x[0])}L${v.sx(v.x[1])} ${v.sy(slope * v.x[1])}`
</script>

<Plot label={words.corner} controls>
  {#snippet children(box)}
    {@const v = viewOf(box)}
    <Axes view={v} x="x" numbers="x" />
    <Line d={v.path(model.graph.f, undefined, 2)} width={6} />
    {#if model.seen.left && model.seen.right}
      <Line d={line(v, -Math.sign(model.c))} tone={3} width={2} dashed faint />
      <Label x={v.sx(-1.1 / model.times)} y={v.sy(-0.42 / model.times)} text={words.left} tone={3} within={box.width} />
      <Label x={v.sx(1.1 / model.times)} y={v.sy(-0.42 / model.times)} text={words.right} tone={3} within={box.width} />
    {/if}
    <Line d={line(v, model.slope)} tone={3} width={2.5} />
    <Line d="M{v.sx(0)} {v.sy(0)}H{v.sx(c)}" tone={1} width={4} />
    <circle class="fixed" cx={v.sx(0)} cy={v.sy(0)} r="7" />
    <Handle
      view={v}
      x={c}
      y={Math.abs(c)}
      tone="ink"
      label={words.secondPoint}
      value={model.c}
      min={-2.2}
      max={2.2}
      text="h = {short(c, 4)}"
      fresh={!model.touched}
      onmove={(x) => model.cross(x * model.times)}
      onnudge={(dx, dy) => model.cross(Math.round((model.c + (dx || dy) * 0.2) * 10) / 10)}
    />
  {/snippet}
</Plot>

<style>
  .fixed {
    fill: var(--text-strong);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }
</style>

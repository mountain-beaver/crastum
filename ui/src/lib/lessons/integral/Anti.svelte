<script lang="ts">
  // The height 3t² above, and below it a function with that slope. The area from 1 is how much the
  // lower curve has risen.
  import Axes from '../kit/Axes.svelte'
  import { short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import { region } from './area'
  import { cube, FROM, square } from './math'
  import { END_MAX, END_MIN, type IntegralModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: IntegralModel; words: Words } = $props()
  const t = $derived(model.end)
  const F = $derived((x: number) => cube(x) + model.c)

  function views(box: Box) {
    const short = box.height < 260
    const upper = Math.round(box.height * 0.5)
    return {
      top: new View([0, 3.5], [0, short ? 48 : 38], { ...box, top: 2, height: upper - 2 }),
      low: new View([0, 3.5], [-15, 50], { ...box, top: upper + 26, height: box.height - upper - 28 }),
    }
  }
</script>

<Plot label={words.anti} controls>
  {#snippet children(box)}
    {@const { top, low } = views(box)}
    {@const px = top.sx(t)}
    {@const [y0, y1] = [low.sy(F(FROM)), low.sy(F(t))]}
    <Axes view={top} numbers="x" grid={false} clear={px} />
    <path class="area" d={region(top, square, FROM, t)} />
    <Line d={top.path(square, [0, END_MAX])} tone={2} width={3.5} />
    <Line d="M{top.sx(FROM)} {top.sy(0)}V{top.sy(square(FROM))}" width={1.5} />
    <Line d="M{px} {top.sy(0)}V{top.sy(square(t))}" tone={1} width={2.5} />
    <Label x={top.sx(2.2)} y={top.sy(square(2.2)) - 8} text="v = 3t²" tone={2} anchor="end" />

    <path class="split" d="M0 {low.box.top - 8}H{box.width}" />
    <Axes view={low} numbers="none" grid={false} />
    <Line d={low.path(F, [0, END_MAX])} tone={3} width={3.5} />
    <Label x={low.sx(0.1)} y={low.sy(F(0)) - 10} text={model.c ? `F = t³ + ${short(model.c)}` : 'F = t³'} tone={3} anchor="start" />
    <Line d="M{low.sx(FROM)} {y0}H{px}" width={1.5} dashed />
    <Line d="M{px} {y0}V{y1}" tone={3} width={6} />
    <Line d="M{px} {top.sy(0)}V{y1}" width={1} dashed faint />
    <circle class="point" cx={low.sx(FROM)} cy={y0} r="6" />
    <circle class="point" cx={px} cy={y1} r="6" />
    <!-- One value under its point and one above: close together they stay apart. -->
    <Label x={low.sx(FROM)} y={y0 + 22} text="F(1) = {short(F(FROM), 2)}" />
    {#if t > FROM}
      <Label x={px - 12} y={y1 - 8} text="F({short(t, 1)}) = {short(F(t), 2)}" anchor="end" within={box.width} />
    {/if}

    <Handle
      view={top}
      x={t}
      y={0}
      tone={1}
      label={words.rightEdge}
      value={t}
      min={END_MIN}
      max={END_MAX}
      text={words.saidAnti(short(t, 1), short(F(t), 2), short(F(FROM), 2))}
      fresh={!model.touched}
      onmove={(to) => model.stretch(to)}
      onnudge={(dx, dy) => {
        model.stretch(model.end + (dx || dy) * 0.1)
        model.settleStretch()
      }}
      onrelease={() => model.settleStretch()}
    />
  {/snippet}
</Plot>

<style>
  .area {
    fill: var(--link-3);
    fill-opacity: 0.45;
  }

  .split {
    fill: none;
    stroke: var(--line);
  }

  .point {
    fill: var(--text-strong);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }
</style>

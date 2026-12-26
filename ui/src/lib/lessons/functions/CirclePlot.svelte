<script lang="ts">
  // A circle is not a machine: over one input it has two answers. A boundary erases it from below
  // until every input has one.
  import Axes from '../kit/Axes.svelte'
  import { short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Span } from '../kit/view'
  import { answers, doubleFrom, RADIUS } from './math'
  import { AT_MAX, CUT_MAX, CUT_MIN, type FunctionModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: FunctionModel; words: Words } = $props()
  const X: Span = [-4.9, 4.2]
  const Y: Span = [-3.9, 4.7]
  const GRIP = -4.2
  const found = $derived(answers(model.at, model.cut))
  const from = $derived(doubleFrom(model.cut))

  /** The part of the circle between two angles. */
  function arc(v: View, a: number, b: number): string {
    if (b - a < 1e-3) return ''
    const n = Math.ceil((b - a) * 30)
    let d = ''
    for (let i = 0; i <= n; i++) {
      const t = a + ((b - a) * i) / n
      d += `${i ? 'L' : 'M'}${v.sx(RADIUS * Math.cos(t)).toFixed(1)} ${v.sy(RADIUS * Math.sin(t)).toFixed(1)}`
    }
    return d
  }
</script>

<Plot label={words.circlePlot}>
  {#snippet children(box)}
    {@const v = new View(X, Y, box, true)}
    {@const low = Math.asin(model.cut / RADIUS)}
    {@const zero = v.sy(0)}
    {@const px = v.sx(model.at)}
    <Axes view={v} numbers="none" grid={false} />
    <Line d={arc(v, Math.PI - low, 2 * Math.PI + low)} width={2} dashed faint />
    <Line d={arc(v, low, Math.PI - low)} tone={3} width={4} />

    {#if from < RADIUS - 0.05}
      {#if from < 0.05}
        <Line d="M{v.sx(-RADIUS)} {zero}H{v.sx(RADIUS)}" tone={2} width={5} faint />
      {:else}
        <Line d="M{v.sx(-RADIUS)} {zero}H{v.sx(-from)}M{v.sx(from)} {zero}H{v.sx(RADIUS)}" tone={2} width={5} />
      {/if}
      <Line d="M{box.width - 34} 36h20" tone={2} width={5} />
      <Label x={box.width - 14} y={24} text={words.twoAnswers} tone={2} anchor="end" />
    {/if}

    <Line d="M{px} {v.sy(3.5)}V{v.sy(-3.3)}" tone={1} width={2.5} />
    <Label x={px} y={v.sy(-3.3) + 20} text="x = {short(model.at)}" tone={1} within={box.width} />
    <Line d="M0 {v.sy(model.cut)}H{box.width}" width={1.5} dashed />
    {#each found as y (y)}
      <circle class="answer" cx={px} cy={v.sy(y)} r="8" />
    {/each}

    <Handle
      view={v}
      x={model.at}
      y={0}
      tone={1}
      label={words.handleInput}
      value={model.at}
      min={-AT_MAX}
      max={AT_MAX}
      text={words.saidSingle(short(model.at), short(found.length), short(model.cut))}
      fresh={!model.touched}
      onmove={(x) => model.look(x)}
      onnudge={(dx, dy) => model.look(model.at + (dx || dy) * 0.2)}
    />
    <Handle
      view={v}
      x={GRIP}
      y={model.cut}
      tone="ink"
      label={words.handleCut}
      value={model.cut}
      min={CUT_MIN}
      max={CUT_MAX}
      text={words.saidSingle(short(model.at), short(found.length), short(model.cut))}
      axis="y"
      fresh={!model.touched}
      onmove={(_, y) => model.trim(y)}
      onnudge={(dx, dy) => model.trim(model.cut + (dy || dx) * 0.5)}
      onrelease={() => model.settle()}
    />
    {#if model.cut < -1.5}
      <Label x={v.sx(GRIP) + 16} y={v.sy(model.cut) - 10} text={words.boundary} anchor="start" quiet />
    {:else}
      <Label x={v.sx(GRIP)} y={v.sy(model.cut) + 34} text={words.boundary} within={box.width} quiet />
    {/if}
  {/snippet}
</Plot>

<style>
  .answer {
    fill: var(--link-2);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }
</style>

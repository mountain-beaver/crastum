<script lang="ts">
  // b to the x and its tangent. The tangent leaves the axis "height over slope" to the left of the
  // point, the same everywhere; for e that length is 1.
  import Axes from '../kit/Axes.svelte'
  import { num, short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View } from '../kit/view'
  import { isNatural, slopePerHeight } from './math'
  import { AT_MAX, AT_MIN, type ExponentialModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ExponentialModel; words: Words } = $props()
  const x = $derived(model.at)
  const h = $derived(model.base ** x)
  const k = $derived(slopePerHeight(model.base))
  const run = $derived(1 / k)
</script>

<Plot label={words.basePlot} controls>
  {#snippet children(box)}
    {@const v = new View([-3.8, 2.4], [-2.7, 9.4], box)}
    {@const [px, py, foot, zero] = [v.sx(x), v.sy(h), v.sx(x - run), v.sy(0)]}
    <Axes view={v} x="x" numbers="x" />
    <Line d={v.path((t) => model.base ** t)} tone={3} width={3.5} />
    <Line d="M{foot} {zero}L{v.sx(x + 0.6)} {v.sy(h * (1 + 0.6 * k))}" tone={2} width={2.5} />
    <Line d="M{px} {zero}V{py}" tone={3} width={2} dashed />
    <Line d="M{foot} {zero}H{px}" tone={2} width={5} />
    <Line d="M{v.sx(x - 1)} {zero - 9}v18" width={2} />
    <circle class="leaves" cx={foot} cy={zero} r="6" />
    <Label x={(foot + px) / 2} y={zero + 36} text={words.run(num(run, 2))} tone={2} within={box.width} />
    <Label x={px - 12} y={py - 16} text={num(h, 2)} tone={3} anchor="end" within={box.width} />
    {#if !isNatural(model.base)}
      <Label x={v.sx(x - 1)} y={zero + 54} text={words.oneBack} within={box.width} quiet />
    {/if}
    <Handle
      view={v}
      {x}
      y={h}
      tone={3}
      label={words.handlePoint}
      value={x}
      min={AT_MIN}
      max={AT_MAX}
      text="x = {short(x)}. {words.saidBase(num(model.base, 2), num(k, 2))}"
      fresh={!model.touched}
      onmove={(to) => model.visit(to)}
      onnudge={(dx, dy) => model.visit(x + (dx || dy) * 0.1)}
    />
  {/snippet}
</Plot>

<style>
  .leaves {
    fill: var(--link-2);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }
</style>

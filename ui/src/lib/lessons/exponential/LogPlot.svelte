<script lang="ts">
  // The curve of doublings read backwards: a height is chosen, the number of doublings is found.
  import Axes from '../kit/Axes.svelte'
  import { short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View } from '../kit/view'
  import { doubled, FROM, log2 } from './math'
  import { AMOUNT_MAX, type ExponentialModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ExponentialModel; words: Words } = $props()
  const a = $derived(model.amount)
  const n = $derived(log2(a))
  /** How many doublings farther than the number 5. */
  const more = $derived(n - log2(FROM))
  const signed = $derived(`${more < -0.005 ? '−' : '+'} ${short(Math.abs(more))}`)
</script>

<Plot label={words.logPlot} controls>
  {#snippet children(box)}
    {@const v = new View([-0.7, 6.7], [-8, 104], box)}
    {@const [px, py, zero, wall] = [v.sx(n), v.sy(a), v.sy(0), v.sx(0)]}
    {@const five = v.sx(log2(FROM))}
    <Axes view={v} x={words.doublings} numbers="x" grid={false} every={52} />
    <Line d={v.path(doubled, [0, 6])} tone={3} width={3.5} />

    <Line d="M{wall} {v.sy(FROM)}H{five}V{zero}" width={1.5} dashed faint />
    {#if Math.abs(px - five) > 14}
      <Line d="M{five} {zero - 16}H{px}" tone={1} width={3} arrow />
      <Line d="M{five} {zero - 22}v12" tone={1} width={2} />
      <Label x={(five + px) / 2} y={zero - 26} text={words.more(signed)} tone={1} within={box.width} />
    {/if}

    <Line d="M{wall} {py}H{px}" tone={3} width={2} dashed />
    <Line d="M{px} {py}V{zero}" tone={1} width={2.5} />
    <circle class="on" cx={px} cy={py} r="6" />
    <circle class="steps" cx={px} cy={zero} r="6" />
    <!-- A small number stays above the arrow that counts from five. -->
    <Label x={wall + 20} y={Math.min(py - 10, zero - 48)} text={short(a)} tone={3} anchor="start" />
    <Handle
      view={v}
      x={0}
      y={a}
      tone={3}
      label={words.handleAmount}
      value={a}
      min={1}
      max={AMOUNT_MAX}
      text={words.saidLog(short(a), short(n))}
      axis="y"
      fresh={!model.touched}
      onmove={(_, y) => model.take(y)}
      onnudge={(dx, dy) => model.take(a + (dy || dx))}
      onrelease={() => model.settle()}
    />
  {/snippet}
</Plot>

<style>
  circle {
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }

  .on {
    fill: var(--link-3);
  }

  .steps {
    fill: var(--link-1);
  }
</style>

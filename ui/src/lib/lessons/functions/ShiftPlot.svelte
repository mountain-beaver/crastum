<script lang="ts">
  // A new machine built around the old one: the input is changed, the old rule answers, the answer
  // is changed. The way of one input is drawn over the three curves.
  import Axes from '../kit/Axes.svelte'
  import { short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View } from '../kit/view'
  import { inside, ruleOf } from './format'
  import { changed, HILL_X, HILL_Y, hill, TARGET } from './math'
  import { PROBE_MAX, type FunctionModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: FunctionModel; words: Words } = $props()
  const g = $derived(changed(model.inner, model.outer))
  const target = changed(TARGET.inner, TARGET.outer)
  const x = $derived(model.probe)
  /** What the old rule is given, and what it answers. */
  const u = $derived(x + model.inner)
  const old = $derived(hill(u))
  const matched = $derived(model.inner === TARGET.inner && model.outer === TARGET.outer)
  const plain = $derived(model.inner === 0 && model.outer === 0)
  /** The name of the new hill stands on the side of its top away from the input, unless f(x) is there. */
  const left = $derived(model.inner !== 0 && x >= -model.inner)
</script>

<Plot label={words.hillPlot} controls>
  {#snippet children(box)}
    {@const v = new View(HILL_X, HILL_Y, box)}
    {@const [px, pu, zero] = [v.sx(x), v.sx(u), v.sy(0)]}
    {@const close = Math.abs(px - pu) < 96}
    <Axes view={v} x="x" clear={px} />
    <Line d={v.path(hill)} width={2} faint />
    <Line d={v.path(target)} width={2} dashed />
    <Line d={v.path(g)} tone={3} width={3.5} />

    {#if !plain}<Label x={v.sx(0) - 12} y={v.sy(4) - 10} text="f(x)" anchor="end" quiet />{/if}
    {#if !matched}<Label x={v.sx(-TARGET.inner)} y={v.sy(4 + TARGET.outer) - 10} text={words.target} quiet />{/if}
    <Label x={v.sx(-model.inner) + (left ? -12 : 12)} y={v.sy(4 + model.outer) - 10} text="g(x)" tone={3} anchor={left ? 'end' : 'start'} within={box.width} />

    <Line d="M{pu} {zero}V{v.sy(old)}H{px}" width={1.5} dashed />
    {#if Math.abs(pu - px) > 12}
      <Line d="M{px} {zero}H{pu}" tone={1} width={4} arrow />
      <circle class="inner" cx={pu} cy={zero} r="6" />
    {/if}
    {#if model.outer !== 0}
      <Line d="M{px} {v.sy(old)}V{v.sy(g(x))}" tone={2} width={4} arrow />
    {/if}
    <circle class="old" cx={pu} cy={v.sy(old)} r="5" />
    <circle class="new" cx={px} cy={v.sy(g(x))} r="7" />

    <Handle
      view={v}
      {x}
      y={0}
      tone={1}
      label={words.handleInput}
      value={x}
      min={-PROBE_MAX}
      max={PROBE_MAX}
      text={words.saidShift(ruleOf(model.inner, model.outer), short(x), short(g(x)))}
      onmove={(to) => model.try(to)}
      onnudge={(dx, dy) => model.try(x + (dx || dy) * 0.5)}
    />
    <Label x={px} y={zero + (g(x) < 0 ? -24 : 34)} text="{words.input} {short(x)}" tone={1} within={box.width} />
    {#if model.inner !== 0}
      {@const above = old < 0}
      {@const stacked = close && above === g(x) < 0}
      <Label x={pu} y={zero + (above ? (stacked ? -42 : -24) : stacked ? 52 : 34)} text="{inside(model.inner)} = {short(u)}" tone={1} within={box.width} />
    {/if}
  {/snippet}
</Plot>

<style>
  circle {
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }

  .inner {
    fill: var(--link-1);
  }

  .old {
    fill: var(--text-strong);
  }

  .new {
    fill: var(--link-3);
  }
</style>

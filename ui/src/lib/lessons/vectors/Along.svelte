<script lang="ts">
  // How much of b lies along a: the shadow of b on the line of a, and the number made of the parts.
  import { short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import Readout from '../kit/Readout.svelte'
  import Arrow from './Arrow.svelte'
  import Grid from './Grid.svelte'
  import { ALONG } from './math'
  import { B_X, type VectorModel } from './model.svelte'
  import { pair } from './pair'
  import { add, planeView, times } from './plane'
  import type { Words } from './words'

  let { model, words }: { model: VectorModel; words: Words } = $props()
  const b = $derived(model.other)
  /** A negative number in a product is written in brackets. */
  const factor = (n: number) => (n < 0 ? `(${short(n, 0)})` : short(n, 0))
  const sum = $derived(`a · b = ${ALONG[0]}·${factor(b[0])} + ${ALONG[1]}·${factor(b[1])}`)
  const corner = $derived(model.product === 0 && (b[0] !== 0 || b[1] !== 0))
</script>

<Plot label={words.comparing}>
  {#snippet children(box)}
    {@const v = planeView(box, [-5.6, 5.6], [-3.4, 4.6])}
    {@const s = model.shadow}
    <Grid view={v} />
    <Line d="M{v.sx(-3 * ALONG[0])} {v.sy(-3 * ALONG[1])}L{v.sx(3 * ALONG[0])} {v.sy(3 * ALONG[1])}" width={1.5} dashed faint />
    {#if model.product !== 0}
      <!-- Under the arrow a, so that both stay in sight. -->
      <Line d="M{v.sx(0)} {v.sy(0)}L{v.sx(s[0])} {v.sy(s[1])}" tone={3} width={11} />
      <Label x={v.sx(s[0] / 2) + 10} y={v.sy(s[1] / 2) + 26} text={words.shadow} tone={3} anchor="start" within={box.width} />
    {/if}
    <Arrow view={v} step={ALONG} tone={1} label="a" side={-1} along={0.9} />
    <Line d="M{v.sx(b[0])} {v.sy(b[1])}L{v.sx(s[0])} {v.sy(s[1])}" width={1.5} dashed />
    {#if corner}
      {@const u = times(0.5 / Math.hypot(...ALONG), ALONG)}
      {@const w = times(0.5 / Math.hypot(...b), b)}
      {@const bend = add(u, w)}
      <path class="corner" aria-hidden="true" d="M{v.sx(u[0])} {v.sy(u[1])}L{v.sx(bend[0])} {v.sy(bend[1])}L{v.sx(w[0])} {v.sy(w[1])}" />
    {/if}
    <Arrow view={v} step={b} tone={2} held label="b" side={model.product < 0 ? -1 : 1} />
    <Handle
      view={v}
      x={b[0]}
      y={b[1]}
      tone={2}
      label={words.tipOther}
      value={b[0]}
      min={B_X[0]}
      max={B_X[1]}
      text={words.saidDot({ b: pair(b), n: short(model.product, 0) })}
      axis="both"
      fresh={!model.touched}
      onmove={(x, y) => model.turnTo([x, y])}
      onnudge={(dx, dy) => model.turnTo([b[0] + dx, b[1] + dy])}
    />
  {/snippet}
</Plot>
<Readout label={sum} value={short(model.product, 0)} tone={3} />

<style>
  .corner {
    fill: none;
    stroke: var(--text-strong);
    stroke-width: 1.75;
  }
</style>

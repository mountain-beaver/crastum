<script lang="ts">
  // The throws and the curve through them: what it was fitted to, and what it has never seen.
  import Axes from '../kit/Axes.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box, type Span } from '../kit/view'
  import Points from '../linear-regression/Points.svelte'
  import { START } from '../types'
  import { BASE, BEST, FIVE, fitPolynomial, KNOWN, NEW, TOP } from './math'
  import type { CurveModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: CurveModel; words: Words } = $props()

  /** The angles of the first throws: beyond them a high degree only flies away. */
  const SPAN: Span = [Math.min(...KNOWN.slice(0, BASE).map(([x]) => x)), Math.max(...KNOWN.slice(0, BASE).map(([x]) => x))]
  const rivals = [fitPolynomial(KNOWN.slice(0, BASE), TOP), fitPolynomial(KNOWN.slice(0, BASE), BEST)]

  const uid = $props.id()
  const scene = $derived(model.scene)
  const start = $derived(scene === START)
  const peek = $derived(scene === 'peek')
  const fresh = $derived(start ? model.guessed : scene === 'new' ? model.shown : scene === 'more')
  // A low stage needs more sky above the throws, for the two numbers that stand there.
  const viewOf = (box: Box) => new View([0, 60], [0, box.height < 420 ? 17 : 14], box)
</script>

<Plot label={words.plot} controls>
  {#snippet children(box)}
    {@const v = viewOf(box)}
    {@const small = box.width < 500}
    <Axes view={v} x={words.angle} y={words.distance} floor={v.iy(box.height - 24)} everyY={box.height < 420 ? 48 : 72} />
    <!-- A high degree flies far out: it is cut at the axis, clear of the slider below. -->
    <clipPath id="{uid}-sky"><rect width={box.width} height={box.height - 24} /></clipPath>

    <g clip-path="url(#{uid}-sky)">
      {#if start}
        <Line d={v.path(rivals[0], SPAN)} tone={2} width={3} />
        <Line d={v.path(rivals[1], SPAN)} tone={2} width={3} dashed />
        <Line d="M64 36h30" tone={2} width={3} />
        <Label x={104} y={41} text={words.exact} tone={2} anchor="start" />
        <Line d="M64 60h30" tone={2} width={3} dashed />
        <Label x={104} y={65} text={words.smooth} tone={2} anchor="start" />
      {:else}
        <Line d={v.path(model.curve, SPAN)} tone={2} width={3.5} />
      {/if}

      {#if fresh}
        <Points view={v} points={NEW} tone={3} hollow r={small ? 3 : 4} model={start || scene === 'more' ? undefined : model.curve} missTone={3} />
      {/if}
      {#if peek && model.done}<Points view={v} points={NEW} hollow r={small ? 3 : 4} />{/if}
      <Points view={v} points={model.known} tone={1} r={model.count > BASE ? (small ? 2.5 : 4) : small ? 4.5 : 6} model={start || peek || scene === 'more' ? undefined : model.curve} missTone={1} />
      {#if peek}<Points view={v} points={FIVE} tone={3} r={small ? 4.5 : 6} model={model.curve} missTone={3} />{/if}
    </g>
  {/snippet}
</Plot>

<script lang="ts">
  // The tack: its share of "point up" throw after throw, and the line the learner sets by hand.
  import { Button } from '../../ui'
  import Axes from '../kit/Axes.svelte'
  import { num } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import Readout from '../kit/Readout.svelte'
  import { View, type Box } from '../kit/view'
  import { shareAfter, TACK_THROWS } from './math'
  import { ENOUGH, type ChanceModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ChanceModel; words: Words } = $props()

  /** Room for the numbers of the share, left of the chart. */
  const EDGE = 40
  const MARKS = [0.2, 0.4, 0.6, 0.8, 1]
  const uid = $props.id()
  /** What the controls take beyond the foot of the plot when they wrap (a small or zoomed window). */
  let controls = $state(0)
  const extra = $derived(Math.max(0, controls - 82))
  const xmax = $derived(Math.max(20, model.asked * 1.08))

  /** Below the number on top, above the last throws. */
  function viewOf(box: Box): View {
    const top = box.height > 420 ? 96 : 60
    return new View([0, xmax], [0, 1.02], { left: EDGE, top, width: Math.max(1, box.width - EDGE), height: Math.max(40, box.height - top - 46 - extra) })
  }

  /** One point every couple of pixels is all a screen can show. */
  function curve(v: View, shown: number): string {
    if (shown < 1) return ''
    const step = Math.max(1, Math.floor((shown * 2) / v.box.width))
    let d = ''
    for (let n = 1; n < shown; n += step) d += `${d ? 'L' : 'M'}${v.sx(n).toFixed(1)} ${v.sy(shareAfter(n)).toFixed(1)}`
    return `${d}${d ? 'L' : 'M'}${v.sx(shown).toFixed(1)} ${v.sy(shareAfter(shown)).toFixed(1)}`
  }

  const note = $derived.by(() => {
    if (model.judged === 'yes') return words.onLine
    if (model.judged === 'off') return words.offLine
    if (model.full) return words.capped
    return model.ready ? '' : words.notYet(num(ENOUGH, 0))
  })
</script>

<Readout
  label={model.shown ? words.shareAfter(num(model.shown, 0), model.shown) : words.noThrows}
  value={model.shown ? num(model.share, 2) : '?'}
  tone={3}
/>

<Plot label={words.chart} controls>
  {#snippet children(box)}
    {@const v = viewOf(box)}
    <!-- The lines of the grid end with the chart: the strip and the buttons stay clean. -->
    <clipPath id="{uid}-chart"><rect width={box.width} height={v.box.top + v.box.height + 26} /></clipPath>
    <g clip-path="url(#{uid}-chart)">
      <Axes view={v} x={words.throwsAxis} numbers="x" everyY={48} />
    </g>
    <g aria-hidden="true">
      {#each MARKS as mark (mark)}
        <text class="quiet" x={EDGE - 8} y={v.sy(mark) + 4} text-anchor="end">{num(mark, 1)}</text>
      {/each}
    </g>
    <Line d={curve(v, model.shown)} tone={3} width={2.5} />
    {#if model.shown <= 60}
      {#each { length: model.shown } as _, i (i)}
        <circle class="point" cx={v.sx(i + 1)} cy={v.sy(shareAfter(i + 1))} r="2.5" />
      {/each}
    {/if}

    {@const py = v.sy(model.estimate)}
    {@const hx = xmax * 0.72}
    <Line d="M{EDGE} {py}H{box.width}" tone={3} width={1.5} dashed />
    <!-- Above the line near the floor, below it near the top, else away from the curve. -->
    {@const above = py > v.sy(0) - 28 || (py > v.sy(1) + 28 && model.estimate > model.share)}
    <Label x={v.sx(hx) - 30} y={py + (above ? -10 : 20)} text={words.myLine(num(model.estimate, 2))} tone={3} anchor="end" within={box.width} />
    <Handle
      view={v}
      x={hx}
      y={model.estimate}
      tone={3}
      label={words.estimate}
      value={model.estimate}
      min={0.1}
      max={1}
      text={num(model.estimate, 2)}
      axis="y"
      fresh={!model.touched}
      onmove={(_, y) => model.setEstimate(y)}
      onnudge={(dx, dy) => model.setEstimate(model.estimate + (dy || dx) * 0.01)}
    />

    {#if model.shown}
      <!-- As many of the last throws as fit between the two captions. -->
      {@const count = Math.max(6, Math.min(24, Math.floor((box.width - 232) / 10)))}
      {@const from = Math.max(0, model.shown - count)}
      <g aria-hidden="true">
        <text class="quiet" x="12" y={box.height - extra - 6}>{words.lastThrows}</text>
        {#each TACK_THROWS.slice(from, model.shown) as up, i (from + i)}
          <circle class="throw" class:up cx={96 + i * 10} cy={box.height - extra - 10} r="3.5" />
        {/each}
        <!-- Fixed places, wide enough for the longer language. -->
        <circle class="throw up" cx={box.width - 114} cy={box.height - extra - 10} r="3.5" />
        <text class="quiet" x={box.width - 107} y={box.height - extra - 6}>{words.up}</text>
        <circle class="throw" cx={box.width - 64} cy={box.height - extra - 10} r="3.5" />
        <text class="quiet" x={box.width - 57} y={box.height - extra - 6}>{words.side}</text>
      </g>
    {/if}
  {/snippet}
</Plot>

<div class="model-controls veiled" bind:clientHeight={controls}>
  <div class="row" role="group" aria-label={words.throwGroup}>
    {#each [1, 10, 500] as times (times)}
      <Button aria-disabled={model.full ? 'true' : undefined} onclick={() => model.toss(times)}>{words.throwN(num(times, 0))}</Button>
    {/each}
    <Button variant="primary" aria-disabled={model.ready ? undefined : 'true'} onclick={() => model.judge()}>{words.check}</Button>
  </div>
  <p class="note" role="status">{note}</p>
</div>

<style>
  .point {
    fill: var(--link-3);
  }

  .quiet {
    fill: var(--text-muted);
    font-size: 12px;
  }

  .throw {
    fill: none;
    stroke: var(--link-1);
    stroke-width: 1.5;
  }

  .throw.up {
    fill: var(--link-1);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .row :global(.btn[aria-disabled='true']) {
    opacity: 0.45;
    cursor: default;
  }

  .note {
    width: 100%;
    min-height: 1.4em;
    color: var(--text-muted);
    font-size: var(--text-small);
    line-height: 1.4;
  }
</style>

<script lang="ts">
  // Two scales of doublings: equal lengths multiply by equal factors, so sliding one multiplies.
  // Below them the same walk is drawn from two places.
  import Handle from '../kit/Handle.svelte'
  import { short } from '../kit/format'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View } from '../kit/view'
  import { BIG, log2, MARKS, RULER_END, SMALL } from './math'
  import { FACTOR_MAX, type ExponentialModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ExponentialModel; words: Words } = $props()
  const shift = $derived(log2(model.factor))
  const END = log2(RULER_END)
  /** The marks of the question are drawn stronger. */
  const asked = (v: number) => v === SMALL || v === BIG
  /** Powers of two stand by the edge, the marks between them one row farther, so none run together. */
  const row = (v: number) => (Number.isInteger(log2(v)) ? 0 : 17)
</script>

<Plot label={words.rulerPlot}>
  {#snippet children(box)}
    {@const v = new View([-0.68, END + 0.5], [0, 1], box)}
    {@const upper = Math.round(box.height * 0.42)}
    {@const lower = upper + 44}
    <rect class="stick" x={v.sx(shift) - 8} y={upper - 50} width={Math.max(0, box.width - v.sx(shift) + 30)} height="50" rx="6" />
    <rect class="stick" x={v.sx(0) - 8} y={lower} width={v.sx(END) - v.sx(0) + 24} height="50" rx="6" />
    <Line d="M{v.sx(shift)} {upper}V{lower}" tone={3} width={2} />
    {#each MARKS as mark (mark)}
      {@const low = v.sx(log2(mark))}
      {@const up = v.sx(log2(mark) + shift)}
      <Line d="M{low} {lower}v10" width={asked(mark) ? 3 : 1.5} />
      <Label x={low} y={lower + 27 + row(mark)} text={short(mark)} tone={mark === model.factor ? 3 : 'ink'} quiet={!asked(mark) && mark !== model.factor} grounded />
      {#if up <= box.width - 10}
        <Line d="M{up} {upper}v-10" width={asked(mark) ? 3 : 1.5} />
        <Label x={up} y={upper - 17 - row(mark)} text={short(mark)} quiet={!asked(mark)} grounded />
      {/if}
    {/each}
    {#if model.factor > 1}
      {#each [1, SMALL].filter((from) => from * model.factor <= RULER_END) as from, n (from)}
        {@const y = lower + 50 + 34 + n * 38}
        <Line d="M{v.sx(log2(from))} {y - 5}v10M{v.sx(log2(from))} {y}H{v.sx(log2(from * model.factor))}" tone={3} width={2.5} arrow />
        <Label x={(v.sx(log2(from)) + v.sx(log2(from * model.factor))) / 2} y={y - 9} text="× {short(model.factor)}" tone={3} />
      {/each}
    {/if}
    <Handle
      view={v}
      x={shift}
      y={v.iy(upper - 76)}
      tone={1}
      label={words.handleRuler}
      value={model.factor}
      min={1}
      max={FACTOR_MAX}
      text={words.saidRuler(short(model.factor))}
      fresh={!model.touched}
      onmove={(x) => model.slide(2 ** x)}
      onnudge={(dx, dy) => model.slide(model.factor + (dx || dy))}
      onrelease={() => model.read()}
    />
  {/snippet}
</Plot>

<style>
  .stick {
    fill: var(--surface-raised);
  }
</style>

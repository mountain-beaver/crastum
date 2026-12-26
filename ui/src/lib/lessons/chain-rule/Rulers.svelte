<script lang="ts">
  // Number lines under each other, all to the same scale. A step on the first one causes a step on
  // each line below; the step above is laid off inside the new one, so it can be counted.
  import { short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { ticks, View, type Box } from '../kit/view'
  import type { Chain } from './chain'
  import { DX_MAX, DX_MIN, type ChainModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words, chain }: { model: ChainModel; words: Words; chain: Chain } = $props()

  function layout(box: Box) {
    const short = box.height < 340
    const top = model.scene === 'rates' ? (short ? 56 : 112) : short ? 6 : 40
    const room = box.height - top - 4
    const gap = Math.min(176, room / chain.rows.length)
    const first = top + (room - gap * chain.rows.length) / 2
    return { gap, line: (i: number) => Math.round(first + gap * (i + 0.6)) }
  }

  const rowView = (box: Box, i: number, y: number) =>
    new View([chain.rows[i].at - chain.anchor * chain.span, chain.rows[i].at + (1 - chain.anchor) * chain.span], [-1, 1], { left: 0, top: y - 20, width: box.width, height: 40 })

  /** Where the previous step ends inside this one, in pixels from the start. */
  function notches(mine: number, before: number): number[] {
    const unit = Math.abs(before)
    if (unit < 4) return []
    const n = Math.floor(Math.abs(mine) / unit - 0.02)
    return Array.from({ length: Math.max(0, n) }, (_, k) => Math.sign(mine) * unit * (k + 1)).filter((x) => Math.abs(x) < Math.abs(mine) - 1.5)
  }
</script>

<Plot label={words.chain} controls>
  {#snippet children(box)}
    {@const { gap, line } = layout(box)}
    {@const thick = gap > 90 ? 14 : 9}
    {@const scale = box.width / chain.span}
    {#each chain.rows as row, i (row.name)}
      {@const y = line(i)}
      {@const v = rowView(box, i, y)}
      {@const px = v.sx(row.at)}
      {@const length = row.step * scale}
      {@const before = i ? chain.rows[i - 1].step * scale : 0}
      <!-- The line with the handle writes its step higher, clear of the ring. -->
      {@const held = i === 0 && model.scene === 'rates'}
      <path class="ruler" d="M0 {y}H{box.width}" />
      {#each ticks(v.x, box.width / 90) as t (t)}
        {@const x = v.sx(t)}
        <path class="tick" d="M{x} {y}v6" />
        {#if gap >= 52 && x > 14 && x < box.width - (row.factor ? 36 + row.factor.length * (gap > 90 ? 13 : 9) : 16)}
          <text class="number" class:large={gap > 90} x={x} y={y + (gap > 90 ? 24 : 21)} aria-hidden="true">{short(t, 2)}</text>
        {/if}
      {/each}
      {#if i}
        <path class="ghost tone-{chain.rows[i - 1].tone}" style:stroke-width="{thick + 8}px" d="M{px} {y}h{before}" />
      {/if}
      <Line d="M{px} {y}h{length}" tone={row.tone} width={thick} />
      {#each notches(length, before) as at (at)}
        <path class="notch" d="M{px + at} {y - thick / 2 - 1}v{thick + 2}" />
      {/each}
      <circle class="start" cx={px} cy={y} r="5" />
      <Label x={row.step < 0 ? px : px - 2} y={y - (gap > 90 ? 24 : held ? 21 : 15)} text={`d${row.name} = ${short(row.step, 2)}`} tone={row.tone} anchor={row.step < 0 ? 'end' : 'start'} within={box.width} />
      <Label x={box.width - 10} y={y - (gap > 90 ? 24 : 15)} text={row.rule} anchor="end" within={box.width} quiet />
      {#if row.factor}
        <text class="factor tone-{row.tone}" class:big={gap > 90} x={box.width - 12} y={y + (gap > 90 ? 34 : 21)} aria-hidden="true">{row.factor}</text>
      {/if}
      {#if held}
        <Handle
          view={v}
          x={row.at + row.step}
          y={0}
          tone={1}
          label={words.handleStep}
          value={model.dx}
          min={DX_MIN}
          max={DX_MAX}
          text={`dx = ${short(model.dx, 2)}`}
          fresh={!model.touched}
          onmove={(x) => model.step(x - row.at)}
          onnudge={(dx, dy) => model.step(model.dx + (dx || dy) * 0.05)}
        />
      {/if}
    {/each}
  {/snippet}
</Plot>

<style>
  path {
    fill: none;
  }

  .ruler {
    stroke: var(--line-strong);
    stroke-width: 1.5;
  }

  .tick {
    stroke: var(--line-strong);
  }

  .number {
    fill: var(--text-muted);
    font-size: 12px;
    text-anchor: middle;
    font-variant-numeric: tabular-nums;
  }

  .large {
    font-size: 14px;
  }

  .ghost {
    stroke: var(--tone);
    stroke-linecap: round;
    opacity: 0.26;
  }

  .notch {
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }

  .start {
    fill: var(--text-strong);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }

  .factor {
    fill: var(--tone);
    stroke: var(--surface-sunken);
    stroke-width: 5;
    paint-order: stroke;
    font-size: 15px;
    font-weight: var(--weight-semibold);
    text-anchor: end;
    font-variant-numeric: tabular-nums;
  }

  .big {
    font-size: 24px;
  }
</style>

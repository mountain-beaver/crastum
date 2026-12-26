<script lang="ts">
  // Every try as a square. Event A takes a part of its width, event B a part of its height, and
  // both are the rectangle where the two parts meet.
  import { num } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import Readout from '../kit/Readout.svelte'
  import { View, type Box } from '../kit/view'
  import type { ChanceModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ChanceModel; words: Words } = $props()

  function viewOf(box: Box): View {
    const top = box.height > 420 ? 108 : 64
    const side = Math.max(60, Math.min(box.width - 88, box.height - top - 40))
    return new View([0, 1], [0, 1], { left: (box.width - side) / 2 + 12, top: top + Math.max(0, (box.height - top - 40 - side) / 2), width: side, height: side })
  }
</script>

<Readout label={words.bothLabel} value={num(model.both, 2)} tone={3} />

<Plot label={words.square}>
  {#snippet children(box)}
    {@const v = viewOf(box)}
    {@const { left, top, width: side } = v.box}
    {@const w = v.sx(model.a) - left}
    {@const h = top + side - v.sy(model.b)}
    <g aria-hidden="true">
      <rect class="all" x={left} y={top} width={side} height={side} />
      <rect class="a" x={left} y={top} width={w} height={side} />
      <rect class="b" x={left} y={v.sy(model.b)} width={side} height={h} />
      <rect class="ground" x={left} y={v.sy(model.b)} width={w} height={h} />
      <rect class="both" x={left} y={v.sy(model.b)} width={w} height={h} />
    </g>
    <Label x={Math.max(left + 30, left + w / 2)} y={top + side + 24} text={words.eventA(num(model.a, 2))} tone={1} within={box.width} />
    <g transform="translate({left - 14} {Math.min(top + side - 30, top + side - h / 2)}) rotate(-90)">
      <Label x={0} y={0} text={words.eventB(num(model.b, 2))} tone={2} />
    </g>
    {#if w > 96 && h > 48}
      <text class="inside" x={left + w / 2} y={top + side - h / 2 + 5} text-anchor="middle" aria-hidden="true">{words.overlap(num(model.both, 2))}</text>
    {/if}
    <Handle
      view={v}
      x={model.a}
      y={model.b}
      tone={3}
      label={words.corner}
      value={model.a}
      min={0.1}
      max={1}
      text={words.cornerAt(num(model.a, 2), num(model.b, 2), num(model.both, 2))}
      axis="both"
      fresh={!model.touched}
      onmove={(x, y) => model.setEvents(x, y)}
      onnudge={(dx, dy) => model.setEvents(model.a + dx * 0.05, model.b + dy * 0.05)}
    />
  {/snippet}
</Plot>

<style>
  .all {
    fill: var(--surface-raised);
    stroke: var(--line-strong);
  }

  .a {
    fill: var(--link-1);
    opacity: 0.26;
  }

  .b {
    fill: var(--link-2);
    opacity: 0.26;
  }

  .ground {
    fill: var(--surface-raised);
  }

  .both {
    fill: var(--link-3);
    fill-opacity: 0.3;
    stroke: var(--link-3);
    stroke-width: 2;
  }

  .inside {
    fill: var(--text-strong);
    font-size: 16px;
    font-weight: var(--weight-medium);
    font-variant-numeric: tabular-nums;
  }
</style>

<script lang="ts">
  // One number that goes on by two roads and meets itself again: what comes back along both is added.
  import { short } from '../kit/format'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import Box from './Box.svelte'
  import { FORK, TARGET } from './math'
  import type { BackModel } from './model.svelte'
  import Slope from './Slope.svelte'
  import { stageOf } from './stage'
  import type { Words } from './words'

  let { model, words }: { model: BackModel; words: Words } = $props()
  const two = $derived(model.two)
  const n = (v: number) => short(v, 2)
</script>

<Plot label={words.net} controls>
  {#snippet children(box)}
    {@const s = stageOf(box, 360, 166)}
    {@const h = s.cx - 140}
    {@const m = s.cx - 30}
    {@const y = s.cx + 65}
    {@const l = s.cx + 150}
    {@const up = s.cy - 46 * s.gap}
    {@const down = s.cy + 40 * s.gap}
    {@const mid = (up + down) / 2}
    <!-- Each share close to its own road, inside the two. -->
    {@const near = Math.max(12, (mid - up) * 0.77 - 20)}
    <g transform="scale({s.scale})">
      <Line d="M{h + 23} {mid - 6}L{m - 23} {up}" width={2} arrow />
      <Line d="M{h + 23} {mid + 6}L{m - 23} {down}" width={2} arrow />
      <Line d="M{m + 23} {up}L{y - 23} {mid - 6}" width={2} arrow />
      <Line d="M{m + 23} {down}L{y - 23} {mid + 6}" width={2} arrow />
      <Line d="M{y + 23} {mid}L{l - 23} {mid}" width={2} arrow />

      <g class="ops" aria-hidden="true">
        <text x={h + 30} y={up}>×w₂ = {n(FORK.w2)}</text>
        <text x={h + 30} y={down + 8}>×w₃ = {n(model.w3)}</text>
        <text x={y} y={mid - 28}>+</text>
        <text x={(y + l) / 2} y={mid - 28}>(y − {TARGET})²</text>
      </g>

      <Box x={h} y={mid} name="h" value={n(FORK.h)} />
      <Box x={m} y={up} name="p" value={n(two.p)} />
      <Box x={m} y={down} name="q" value={n(two.q)} />
      <Box x={y} y={mid} name="y" value={n(two.y)} />
      <Box x={l} y={mid} name="L" value={n(two.loss)} />

      <Slope x={y} y={mid + 36} value={n(two.dy)} />
      <Slope x={m} y={up + 34} value={n(two.dy)} />
      <Slope x={m} y={down + 34} value={n(two.dy)} />
      <!-- What comes back along each road, and the sum of the two under h. -->
      <Slope x={h + 68} y={mid - near} value={n(two.viaP)} />
      <Slope x={h + 68} y={mid + near} value={n(two.viaQ)} />
      <Slope x={h} y={mid + 36} value={n(two.dh)} />
    </g>
  {/snippet}
</Plot>

<style>
  .ops text {
    fill: var(--link-3);
    text-anchor: middle;
    font-size: 13px;
    font-weight: var(--weight-medium);
    font-variant-numeric: tabular-nums;
    text-rendering: geometricPrecision;
  }
</style>

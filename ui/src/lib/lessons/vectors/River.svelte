<script lang="ts">
  // The opening: the same engine in a river and in still water, second by second.
  import { num } from '../kit/format'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import Readout from '../kit/Readout.svelte'
  import Arrow from './Arrow.svelte'
  import { CROSSING, ENGINE, RIVER, WATER } from './math'
  import type { VectorModel } from './model.svelte'
  import { add, planeView, times, type Vec } from './plane'
  import type { Words } from './words'

  let { model, words }: { model: VectorModel; words: Words } = $props()

  const t = $derived(model.play.at)
  const boat = $derived(times(t, add(ENGINE, WATER)))
  const ghost = $derived(times(t, ENGINE))
  /** One engine step and one water step for every whole second behind the boat. */
  const stairs = $derived(Array.from({ length: Math.floor(t + 1e-6) }, (_, s) => times(s, add(ENGINE, WATER))))
  const DRIFTS: readonly Vec[] = [[-6, 4], [-6, 14], [13, 3.5]]
</script>

<Plot label={words.river}>
  {#snippet children(box)}
    {@const v = planeView(box, [-9, 18], [-2, 22])}
    {@const top = v.sy(RIVER)}
    {@const bottom = v.sy(0)}
    <g aria-hidden="true">
      <rect class="water" x="0" y={top} width={box.width} height={bottom - top} />
      <path class="bank" d="M0 {top}H{box.width}M0 {bottom}H{box.width}" />
    </g>
    {#each DRIFTS as at (at.join())}
      <Arrow view={v} from={at} step={WATER} tone={2} width={2} faint />
    {/each}
    <path class="width" d="M{v.sx(17)} {top}V{bottom}" />
    <Label x={v.sx(17) - 8} y={v.sy(11)} text={words.width} anchor="end" quiet />

    {#if model.crossed}
      {#each stairs as from, i (i)}
        <Arrow view={v} {from} step={ENGINE} tone={1} width={3} />
        <Arrow view={v} from={add(from, ENGINE)} step={WATER} tone={2} width={3} />
      {/each}
      {#if t > 0}
        <Line d="M{v.sx(0)} {bottom}L{v.sx(boat[0])} {v.sy(boat[1])}" tone={3} width={3} />
        <Line d="M{v.sx(ghost[0])} {v.sy(ghost[1])}H{v.sx(boat[0])}" width={1.5} dashed faint />
      {/if}
      <circle class="boat still" cx={v.sx(ghost[0])} cy={v.sy(ghost[1])} r="9" />
      <circle class="boat" cx={v.sx(boat[0])} cy={v.sy(boat[1])} r="10" />
      <Label x={v.sx(ghost[0]) - 16} y={v.sy(ghost[1]) + 24} text={words.stillWater} anchor="end" within={box.width} quiet />
      <Label x={v.sx(boat[0]) + 14} y={v.sy(boat[1]) + 24} text={words.withWater} anchor="start" within={box.width} tone={3} />
    {:else}
      <Arrow view={v} step={ENGINE} tone={1} label={words.engine} />
      <Arrow view={v} from={ENGINE} step={WATER} tone={2} label={words.water} along={0.75} />
      <circle class="boat" cx={v.sx(0)} cy={bottom} r="10" />
    {/if}
  {/snippet}
</Plot>
<Readout label={words.time} value={words.seconds(num(Math.floor(Math.min(t, CROSSING) + 1e-6), 0))} />

<style>
  .water {
    fill: var(--link-2);
    opacity: 0.07;
  }

  .bank {
    fill: none;
    stroke: var(--line-strong);
    stroke-width: 3;
  }

  .width {
    fill: none;
    stroke: var(--line-strong);
    stroke-dasharray: 2 6;
  }

  .boat {
    fill: var(--text-strong);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }

  .still {
    fill: var(--surface-sunken);
    stroke: var(--text-muted);
    stroke-width: 2.5;
  }
</style>

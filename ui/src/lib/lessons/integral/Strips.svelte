<script lang="ts">
  // The distance as strips under the speed. Solid: with the speed at the start of each piece. On top
  // of them what the end of the piece would add, and all those boxes pushed together at the right.
  import Axes from '../kit/Axes.svelte'
  import { short } from '../kit/format'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import { rise, SPAN } from './math'
  import type { IntegralModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: IntegralModel; words: Words } = $props()
  const pieces = $derived(Array.from({ length: model.n }, (_, i) => i * model.sums.dt))
  /** Where the pushed-together column stands: behind the end of the time. */
  const STACK = 6.6

  const viewOf = (box: Box) => new View([0, 9], [0, box.height < 260 ? 10.5 : 9.5], { ...box, top: 4, height: box.height - 28 })
</script>

<Plot label={words.strips} controls>
  {#snippet children(box)}
    {@const v = viewOf(box)}
    {@const dt = model.sums.dt}
    {@const w = v.sx(dt) - v.sx(0)}
    <Axes view={v} x={words.time} y={words.speed} />
    {#each pieces as t (t)}
      {@const low = rise(t)}
      {@const high = rise(t + dt)}
      <rect class="strip" x={v.sx(t)} y={v.sy(low)} width={w} height={v.sy(0) - v.sy(low)} />
      <rect class="extra" x={v.sx(t)} y={v.sy(high)} width={w} height={v.sy(low) - v.sy(high)} />
    {/each}
    <Line d={v.path(rise, [0, SPAN])} tone={2} width={3.5} />

    <Line d="M{v.sx(0)} {v.sy(0) - 3}H{v.sx(dt)}" tone={1} width={5} />
    {#if w >= 74}
      <Label x={v.sx(dt / 2)} y={v.sy(0) - 14} text={words.width(short(dt, 2))} tone={1} />
    {:else}
      <!-- Narrow strips: the words stand above the low first ones. -->
      <Label x={v.sx(0) + 30} y={v.sy(3.8)} text={words.width(short(dt, 2))} tone={1} anchor="start" />
    {/if}

    {#if dt <= 2.01}
      <rect class="extra" x={v.sx(STACK)} y={v.sy(rise(SPAN))} width={w} height={v.sy(rise(0)) - v.sy(rise(SPAN))} />
      <path class="level" d="M{v.sx(0)} {v.sy(rise(0))}H{v.sx(STACK) + w}M{v.sx(SPAN)} {v.sy(rise(SPAN))}H{v.sx(STACK) + w}" />
      <Label x={v.sx(STACK) + w / 2} y={v.sy(rise(0)) + 20} text={words.together(short(model.sums.gap, 2))} tone={2} within={box.width} />
    {/if}
  {/snippet}
</Plot>

<style>
  .strip {
    fill: var(--link-3);
    fill-opacity: 0.45;
    stroke: var(--link-3);
    stroke-width: 1;
  }

  .extra {
    fill: var(--link-2);
    fill-opacity: 0.28;
    stroke: var(--link-2);
    stroke-width: 1;
  }

  .level {
    fill: none;
    stroke: var(--link-2);
    stroke-dasharray: 3 6;
    opacity: 0.7;
  }
</style>

<script lang="ts">
  // Hairlines at round values, the two axes, and as few numbers as the plot can do with.
  import { short } from './format'
  import { ticks, type View } from './view'

  interface Props {
    view: View
    /** Names of the axes. */
    x?: string
    y?: string
    /** Numbers along an axis. */
    numbers?: 'both' | 'x' | 'none'
    grid?: boolean
    /** Roughly one line every so many pixels. */
    every?: number
    everyY?: number
    /** No number is written near this place on the axis: the scene writes its own there (pixels). */
    clear?: number
    /** Where the horizontal axis is drawn when the view does not hold y = 0. */
    floor?: number
  }

  let { view, x, y, numbers = 'both', grid = true, every = 84, everyY = 72, clear, floor = 0 }: Props = $props()
  const box = $derived(view.box)
  const right = $derived(box.left + box.width)
  const bottom = $derived(box.top + box.height)
  /** Hairlines run on behind the controls. */
  const below = 200
  const xs = $derived(ticks(view.x, box.width / every))
  const ys = $derived(ticks(view.y, box.height / everyY))
  const line = $derived(Math.min(bottom, Math.max(box.top, view.sy(floor))))
  const wall = $derived(Math.min(right, Math.max(box.left, view.sx(0))))
  const digits = $derived(Math.max(0, Math.ceil(-Math.log10(Math.abs((xs[1] ?? 1) - (xs[0] ?? 0)) || 1) - 1e-9)))
  const digitsY = $derived(Math.max(0, Math.ceil(-Math.log10(Math.abs((ys[1] ?? 1) - (ys[0] ?? 0)) || 1) - 1e-9)))
</script>

<g class="axes" aria-hidden="true">
  {#if grid}
    <path class="hair" d={xs.map((v) => `M${view.sx(v)} ${box.top}V${bottom + below}`).join('') + ys.map((v) => `M${box.left} ${view.sy(v)}H${right}`).join('')} />
  {/if}
  <path class="axis" d="M{box.left} {line}H{right}{grid ? `M${wall} ${box.top}V${bottom + below}` : ''}" />
  {#if numbers !== 'none'}
    {#each xs as v (v)}
      {#if view.sx(v) > box.left + 12 && view.sx(v) < right - (x ? 22 + 8 * x.length : 12) && (v !== 0 || wall > box.left + 1) && (clear === undefined || Math.abs(view.sx(v) - clear) > 52)}
        <text x={view.sx(v) + (v === 0 ? 8 : 0)} y={line + 18} text-anchor={v === 0 ? 'start' : 'middle'}>{short(v, digits)}</text>
      {/if}
    {/each}
  {/if}
  {#if numbers === 'both'}
    {#each ys as v (v)}
      {#if v !== 0 && view.sy(v) > box.top + 26 && view.sy(v) < bottom - 8 && Math.abs(view.sy(v) - line) > 14}
        <text x={wall + 8} y={view.sy(v) + 4} text-anchor="start">{short(v, digitsY)}</text>
      {/if}
    {/each}
  {/if}
  {#if x}<text class="name" x={right - 12} y={line + 18} text-anchor="end">{x}</text>{/if}
  {#if y}<text class="name" x={wall + 8} y={box.top + 18}>{y}</text>{/if}
</g>

<style>
  path {
    fill: none;
  }

  .hair {
    stroke: var(--line);
  }

  .axis {
    stroke: var(--line-strong);
    stroke-width: 1.5;
  }

  text {
    fill: var(--text-muted);
    font-size: 12px;
    text-rendering: geometricPrecision;
    font-variant-numeric: tabular-nums;
  }

  .name {
    font-size: 13px;
  }
</style>

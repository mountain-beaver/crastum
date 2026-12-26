<script lang="ts">
  // The pond of the puzzle: 1024 places for a lily, so that day 20 is one leaf and day 30 is all.
  import Handle from '../kit/Handle.svelte'
  import { short } from '../kit/format'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import { covered, FULL_DAY } from './math'
  import { DAY_MIN, type ExponentialModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ExponentialModel; words: Words } = $props()
  const SIDE = 32
  const hidden = $derived(model.guessed === null)
  const share = $derived(covered(model.pond.value))
  /** The covered part of the pond on a day, as words. */
  const partOf = (day: number) => (day >= FULL_DAY ? words.all : `1/${short(1 / covered(day), 0)}`)

  /** Leaves fill the pond row by row from the bottom; less than one leaf is a small one. */
  function leaves(left: number, top: number, size: number, part: number): string {
    const cell = size / SIDE
    const count = part * SIDE * SIDE
    let d = ''
    for (let i = 0; i < Math.ceil(count - 1e-6); i++) {
      const r = cell * 0.46 * Math.max(0.35, Math.sqrt(Math.min(1, count - i)))
      const x = left + ((i % SIDE) + 0.5) * cell
      const y = top + size - (Math.floor(i / SIDE) + 0.5) * cell
      d += `M${(x - r).toFixed(1)} ${y.toFixed(1)}a${r.toFixed(2)} ${r.toFixed(2)} 0 1 0 ${(2 * r).toFixed(2)} 0a${r.toFixed(2)} ${r.toFixed(2)} 0 1 0 ${(-2 * r).toFixed(2)} 0`
    }
    return d
  }

  function layout(box: Box) {
    const size = Math.max(80, Math.min(box.width - 48, box.height - 118, 460))
    const top = Math.max(34, (box.height - 76 - size) / 2 + 12)
    const axis = new View([-0.6, FULL_DAY + 1.6], [0, 1], { left: 0, top: box.height - 66, width: box.width, height: 26 })
    return { size, top, left: (box.width - size) / 2, axis }
  }
</script>

<Plot label={words.pondPlot}>
  {#snippet children(box)}
    {@const { size, top, left, axis } = layout(box)}
    {@const line = axis.sy(0)}
    <rect class="water" x={left - 6} y={top - 6} width={size + 12} height={size + 12} rx="14" />
    {#if hidden}
      <text class="unknown" x={left + size / 2} y={top + size / 2 + 24} text-anchor="middle" aria-hidden="true">?</text>
    {:else}
      <path class="leaves" d={leaves(left, top, size, share)} />
    {/if}
    <Label x={left - 6} y={top - 16} text={words.dayN(short(hidden ? model.day : Math.round(model.pond.value)))} tone={1} anchor="start" />
    <Label x={left + size + 6} y={top - 16} text={hidden ? words.full : partOf(Math.round(model.pond.value))} tone={hidden ? 'ink' : 3} anchor="end" />

    <Line d="M{axis.sx(DAY_MIN)} {line}H{axis.sx(FULL_DAY)}" width={1.5} />
    {#each [1, 5, 10, 15, 20, 25, 30] as day (day)}
      <Line d="M{axis.sx(day)} {line - 4}v8" width={1.5} />
      <Label x={axis.sx(day)} y={line + 32} text={short(day)} quiet />
    {/each}
    <Handle
      view={axis}
      x={model.day}
      y={0}
      tone={1}
      label={words.handleDay}
      value={model.day}
      min={DAY_MIN}
      max={FULL_DAY}
      text={hidden ? words.saidHidden(short(model.day)) : words.saidPond(short(model.day), partOf(model.day))}
      fresh={!model.touched && hidden}
      onmove={(day) => model.point(day)}
      onnudge={(dx, dy) => model.point(model.day + (dx || dy))}
    />
  {/snippet}
</Plot>

<style>
  .water {
    fill: var(--surface-raised);
  }

  .leaves {
    fill: var(--link-3);
  }

  .unknown {
    fill: var(--text-muted);
    font-size: 64px;
  }
</style>

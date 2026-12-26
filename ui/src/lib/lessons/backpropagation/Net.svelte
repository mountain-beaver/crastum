<script lang="ts">
  // The tiny network from left to right: values above, the slopes that came back under them.
  import { short } from '../kit/format'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { START } from '../types'
  import Box from './Box.svelte'
  import { backward, forward, ORDER, TARGET, X, type Knob, type Slot } from './math'
  import type { BackModel } from './model.svelte'
  import Slope from './Slope.svelte'
  import { stageOf } from './stage'
  import type { Words } from './words'

  let { model, words }: { model: BackModel; words: Words } = $props()

  const scene = $derived(model.scene)
  const run = $derived(model.run)
  const slopes = $derived(backward(model.knobs))
  const shown = $derived(ORDER.slice(0, model.known))
  const waiting = $derived(scene === 'back' && model.opened < ORDER.length ? ORDER[model.opened] : null)
  const closed = $derived(scene === 'closed' && run.a < 0)
  const n = (v: number) => short(v, 2)

  const COLUMNS = [30, 105, 180, 255, 330]

  /** What stands under a place: the slope, its nudged value, a question mark or nothing. */
  function under(slot: Slot): { value?: string } | null {
    if (scene === 'nudge') {
      if (slot !== 'w1' && slot !== 'b' && slot !== 'w2') return null
      return model.nudged.includes(slot) ? { value: `≈ ${short(model.slopeByNudge(slot), 1)}` } : null
    }
    if (shown.includes(slot)) return { value: n(slopes[slot]) }
    return waiting === slot ? {} : null
  }

  const knobLit = (k: Knob) => (scene === 'nudge' && model.last === k) || (scene === 'closed' && k === 'w1')
  const moved = (k: Knob) => (scene === 'nudge' && model.last === k ? forward({ ...model.knobs, [k]: model.knobs[k] + 0.001 }) : null)
</script>

<Plot label={words.net} controls={scene !== START}>
  {#snippet children(box)}
    {@const s = stageOf(box)}
    {@const x = COLUMNS.map((c) => s.cx - 180 + c)}
    {@const nodes = s.cy - 8 - 24 * s.gap}
    {@const ops = nodes - 30 * s.gap - 2}
    {@const chips = s.cy - 8 + 42 * s.gap}
    {@const mid = [0, 1, 2, 3].map((i) => (x[i] + x[i + 1]) / 2)}
    {@const names = ['x', 'a', 'h', 'y', 'L']}
    {@const values = [X, run.a, run.h, run.y, run.loss]}
    {@const places: readonly (Slot | null)[] = [null, 'a', 'h', 'y', null]}
    <g transform="scale({s.scale})">
      {#each [0, 1, 2, 3] as i (i)}
        <g class:shut={closed && i < 2}>
          <Line d="M{x[i] + 23} {nodes}L{x[i + 1] - 23} {nodes}" width={2} arrow />
        </g>
      {/each}
      <path class="feed" d="M{mid[0] - 23} {chips - 20}L{mid[0]} {nodes + 2}L{mid[0] + 23} {chips - 20}M{mid[2]} {chips - 20}V{nodes + 2}" />
      <g class="ops" aria-hidden="true">
        <text x={mid[0]} y={ops}>×w₁ + b</text>
        <text class:gate={scene === 'closed'} class:shut={closed} x={mid[1]} y={ops}>{scene === 'closed' ? `ReLU ${run.a > 0 ? '1' : '0'}` : 'ReLU'}</text>
        <text x={mid[2]} y={ops}>×w₂</text>
        <text x={mid[3]} y={ops}>(y − {TARGET})²</text>
      </g>

      {#each x as at, i (i)}
        <Box x={at} y={nodes} name={names[i]} value={n(values[i])} />
        {@const place = places[i]}
        {@const slope = place ? under(place) : null}
        {#if slope}<Slope x={at} y={nodes + 34} value={slope.value} />{/if}
      {/each}

      {#each [{ k: 'w1', name: 'w₁', at: mid[0] - 25 }, { k: 'b', name: 'b', at: mid[0] + 25 }, { k: 'w2', name: 'w₂', at: mid[2] }] as const as chip (chip.k)}
        {@const after = moved(chip.k)}
        <Box x={chip.at} y={chips} name={chip.name} value={after ? short(model.knobs[chip.k] + 0.001, 3) : n(model.knobs[chip.k])} width={44} knob lit={knobLit(chip.k)} />
        {@const slope = under(chip.k)}
        {#if slope}<Slope x={chip.at} y={chips + 34} value={slope.value} />{/if}
      {/each}
    </g>
  {/snippet}
</Plot>

<style>
  .feed {
    fill: none;
    stroke: var(--link-1);
    stroke-width: 1.5;
    stroke-dasharray: 2 5;
    stroke-linecap: round;
  }

  .ops text {
    fill: var(--link-3);
    text-anchor: middle;
    font-size: 13px;
    font-weight: var(--weight-medium);
    text-rendering: geometricPrecision;
  }

  .ops .gate {
    font-weight: var(--weight-semibold);
    font-size: 14px;
  }

  .ops .shut {
    fill: var(--danger);
  }

  g.shut {
    opacity: 0.3;
  }
</style>

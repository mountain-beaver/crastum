<script lang="ts">
  // Each with each: a square of names against names, one filled cell for every pair below the
  // diagonal. The corner of the square is dragged to make the list longer.
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View } from '../kit/view'
  import './cells.css'
  import { squareArea } from './math'
  import { LONGEST, SHORTEST, type ComplexityModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ComplexityModel; words: Words } = $props()

  /** The cells below the diagonal, and the rest of the square. */
  function cells(n: number, u: number, left: number, top: number) {
    let filled = ''
    let empty = ''
    const gap = u > 9 ? 1 : 0.5
    for (let row = 0; row < n; row++) {
      for (let col = 0; col < n; col++) {
        const d = `M${left + col * u + gap} ${top + row * u + gap}h${u - 2 * gap}v${u - 2 * gap}h${2 * gap - u}z`
        if (col < row) filled += d
        else empty += d
      }
    }
    return { filled, empty }
  }

  /** A drag of the corner: the middle of both directions. An arrow: right and down make it longer. */
  const step = (dx: number, dy: number) => (dx && dy ? dx : dx - dy)
</script>

<Plot label={words.pairsLabel} controls>
  {#snippet children(box)}
    {@const area = squareArea(box)}
    {@const u = area.size / LONGEST}
    {@const side = model.n * u}
    {@const paths = cells(model.n, u, area.left, area.top)}
    {@const view = new View([0, LONGEST], [-LONGEST, 0], { left: area.left, top: area.top, width: area.size, height: area.size })}
    {@const was = Math.floor(model.n / 2)}
    <rect class="room" x={area.left} y={area.top} width={area.size} height={area.size} />
    <path class="cx-cell" d={paths.empty} />
    <path class="cx-work" d={paths.filled} />
    {#if was >= SHORTEST}
      <rect class="cx-was" x={area.left} y={area.top} width={was * u} height={was * u} />
    {/if}
    <Label x={area.left + side / 2} y={area.top - 9} text={words.names(model.n)} tone={1} within={box.width} />
    <Handle
      {view}
      x={model.n}
      y={-model.n}
      tone={1}
      label={words.length}
      value={model.n}
      min={SHORTEST}
      max={LONGEST}
      text={words.names(model.n)}
      axis="both"
      fresh={!model.touched}
      onmove={(x, y) => model.resize((x - y) / 2)}
      onnudge={(dx, dy) => model.resize(model.n + step(dx, dy))}
    />
  {/snippet}
</Plot>

<style>
  .room {
    fill: none;
    stroke: var(--line);
    stroke-dasharray: 2 6;
  }
</style>

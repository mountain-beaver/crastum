<script lang="ts">
  // Each piece with itself and with every earlier one: a cell for each pair, so the table grows as a
  // triangle while the text grows as a line.
  import Dial from '../kit/Dial.svelte'
  import { num } from '../kit/format'
  import Plot from '../kit/Plot.svelte'
  import Readout from '../kit/Readout.svelte'
  import type { Box } from '../kit/view'
  import { LENGTH_MAX } from './math'
  import type { TransformerModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: TransformerModel; words: Words } = $props()

  /** A cell keeps its size whatever the length, so the growth is seen as it is. */
  function layout(box: Box) {
    const top = box.height < 300 ? 56 : 112
    const side = Math.max(1, Math.min(box.width - 32, box.height - top - 8))
    return { cell: side / LENGTH_MAX, x: (box.width - side) / 2, y: top }
  }
</script>

<Readout label={words.pairs} value={num(model.pairs, 0)} tone={3} />

<Plot label={words.table} controls>
  {#snippet children(box)}
    {@const l = layout(box)}
    <g aria-hidden="true">
      <rect class="frame" x={l.x} y={l.y} width={l.cell * LENGTH_MAX} height={l.cell * LENGTH_MAX} rx="4" />
      <path
        class="cells"
        d={Array.from({ length: model.length }, (_, i) => Array.from({ length: i + 1 }, (_, j) => `M${l.x + l.cell * j + 0.6} ${l.y + l.cell * i + 0.6}h${l.cell - 1.2}v${l.cell - 1.2}h${1.2 - l.cell}z`).join('')).join('')}
      />
    </g>
  {/snippet}
</Plot>

<div class="model-controls">
  <Dial label={words.length} text={num(model.length, 0)} value={model.length} min={2} max={LENGTH_MAX} step={1} tone={1} oninput={(n) => model.stretch(n)} onchange={() => model.rest()} />
</div>

<style>
  .frame {
    fill: none;
    stroke: var(--line);
  }

  .cells {
    fill: var(--link-3);
  }

  .model-controls {
    justify-content: center;
  }
</style>

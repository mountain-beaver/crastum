<script lang="ts">
  // Rolls one under another. Each new roll takes a sixth of what still has no six.
  import { Button } from '../../ui'
  import Dial from '../kit/Dial.svelte'
  import { num } from '../kit/format'
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import Readout from '../kit/Readout.svelte'
  import type { Box } from '../kit/view'
  import { atLeastOnce, SIX } from './math'
  import { ROLLS_MAX, type ChanceModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ChanceModel; words: Words } = $props()

  /** What the controls take beyond the foot of the plot when they wrap (a small or zoomed window). */
  let controls = $state(0)
  const extra = $derived(Math.max(0, controls - 82))

  function layout(box: Box) {
    const top = box.height > 420 ? 120 : 78
    const left = 36
    const width = Math.max(1, box.width - left - 60)
    const row = Math.max(8, Math.min(34, (box.height - top - 6 - extra) / ROLLS_MAX))
    return { top, left, width, row }
  }

  const note = $derived({ none: '', few: words.tooFew, many: words.tooMany, fewest: words.isFewest }[model.verdict])
</script>

<Readout label={words.onceLabel} value={num(model.once, 2)} tone={3} />

<Plot label={words.tries} controls>
  {#snippet children(box)}
    {@const l = layout(box)}
    <Label x={l.left} y={l.top - 8} text={words.withSix} tone={1} anchor="start" quiet />
    <Label x={l.left + l.width} y={l.top - 8} text={words.noSix} anchor="end" quiet />
    {#each { length: model.rolls } as _, i (i)}
      {@const p = atLeastOnce(SIX, i + 1)}
      {@const y = l.top + i * l.row}
      {@const h = Math.max(5, l.row - 3)}
      <g aria-hidden="true">
        <text class="n" x={l.left - 8} y={y + h / 2 + 4} text-anchor="end">{i + 1}</text>
        <rect class="none" x={l.left} {y} width={l.width} height={h} />
        <rect class="some" x={l.left} {y} width={l.width * p} height={h} />
        <text class="p" class:now={i === model.rolls - 1} x={l.left + l.width + 8} y={y + h / 2 + 4}>{num(p, 2)}</text>
      </g>
    {/each}
    <path class="half" d="M{l.left + l.width / 2} {l.top - 4}V{l.top + ROLLS_MAX * l.row}" aria-hidden="true" />
    <Label x={l.left + l.width / 2} y={l.top - 8} text="1/2" quiet />
  {/snippet}
</Plot>

<div class="model-controls veiled" bind:clientHeight={controls}>
  <Dial label={words.rollsLabel} text={num(model.rolls, 0)} value={model.rolls} min={1} max={ROLLS_MAX} step={1} oninput={(n) => model.setRolls(n)} />
  <Button variant="primary" onclick={() => model.claimFewest()}>{words.fewest}</Button>
</div>
<!-- Beside the number on top: the verdict moves nothing. -->
<p class="note" role="status">{note}</p>

<style>
  .model-controls :global(.dial) {
    flex-basis: 120px;
  }

  .n,
  .p {
    fill: var(--text-muted);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }

  .p.now {
    fill: var(--link-3);
    font-weight: var(--weight-medium);
  }

  .none {
    fill: var(--surface-raised);
    stroke: var(--line-strong);
  }

  .some {
    fill: var(--link-1);
    opacity: 0.8;
  }

  .half {
    fill: none;
    stroke: var(--text-strong);
    stroke-width: 1.5;
    stroke-dasharray: 3 5;
  }

  .note {
    position: absolute;
    top: var(--space-6);
    right: var(--space-6);
    /* Never over the name of the number on the left. */
    max-width: calc(100% - 232px);
    color: var(--text);
    font-size: var(--text-small);
    line-height: 1.4;
    text-align: end;
  }

  @media (max-width: 1099px) {
    .note {
      top: var(--space-2);
      right: var(--page-gutter);
    }
  }
</style>

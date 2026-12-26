<script lang="ts">
  // All tosses as one bar. Heads and tails pair off to the sides, the heads left over stay in the
  // middle: the same lead takes less and less of a longer series.
  import Dial from '../kit/Dial.svelte'
  import { num } from '../kit/format'
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import Readout from '../kit/Readout.svelte'
  import type { Box } from '../kit/view'
  import { LEAD_MAX, TOSSES_MAX, type ChanceModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ChanceModel; words: Words } = $props()

  /** What the controls take beyond the foot of the plot when they wrap (a small or zoomed window). */
  let controls = $state(0)
  const extra = $derived(Math.max(0, controls - 82))

  function layout(box: Box) {
    const top = box.height > 420 ? 96 : 60
    const left = 24
    const width = Math.max(1, box.width - 2 * left)
    const room = box.height - top - extra
    const height = Math.max(30, Math.min(180, room * 0.34))
    const middle = top + room / 2
    return { left, width, height, y: middle - height / 2, middle }
  }

  const heads = $derived((model.tosses + model.lead) / 2)
  const tails = $derived((model.tosses - model.lead) / 2)
</script>

<Readout label={words.headShare} value={num(model.headShare, 3)} tone={3} />

<Plot label={words.bar} controls>
  {#snippet children(box)}
    {@const l = layout(box)}
    {@const paired = (tails / model.tosses) * l.width}
    {@const lead = (model.lead / model.tosses) * l.width}
    {@const half = l.left + l.width / 2}
    {@const end = l.left + paired + lead}
    <g aria-hidden="true">
      <rect class="paired" x={l.left} y={l.y} width={paired} height={l.height} />
      <rect class="lead" x={l.left + paired} y={l.y} width={lead} height={l.height} />
      <rect class="tails" x={end} y={l.y} width={paired} height={l.height} />
      <path class="half" d="M{half} {l.y - 8}V{l.y + l.height + 14}" />
      <path class="share" d="M{end} {l.y - 4}V{l.y + l.height + 4}" />
      {#if model.lead > 0}<path class="bracket" d="M{l.left + paired} {l.y - 6}v-8H{end}v8" />{/if}
    </g>
    <Label x={half} y={l.y - 24} text={words.unpaired(num(model.lead, 0))} tone={1} within={box.width} />
    <Label x={half} y={l.y + l.height + 32} text={words.half} within={box.width} quiet />
    <Label x={l.left} y={l.y + l.height + 54} text={words.headCount(num(heads, 0))} anchor="start" within={box.width} />
    <Label x={l.left + l.width} y={l.y + l.height + 54} text={words.tailCount(num(tails, 0))} anchor="end" within={box.width} />
  {/snippet}
</Plot>

<div class="model-controls veiled" bind:clientHeight={controls}>
  <Dial label={words.tosses} text={num(model.tosses, 0)} value={model.tosses} min={10} max={TOSSES_MAX} step={10} oninput={(n) => model.setSeries(n, model.lead)} />
  <Dial label={words.ahead} text={num(model.lead, 0)} value={model.lead} min={0} max={Math.min(LEAD_MAX, model.tosses)} step={2} tone={1} oninput={(d) => model.setSeries(model.tosses, d)} />
</div>

<style>
  /* Two sliders side by side even in a narrow column. */
  .model-controls :global(.dial) {
    flex-basis: 120px;
  }

  .paired {
    fill: var(--link-1);
    opacity: 0.34;
  }

  .lead {
    fill: var(--link-1);
  }

  .tails {
    fill: var(--surface-raised);
    stroke: var(--line-strong);
  }

  path {
    fill: none;
  }

  .half {
    stroke: var(--text-strong);
    stroke-width: 1.5;
    stroke-dasharray: 3 5;
  }

  .share {
    stroke: var(--link-3);
    stroke-width: 3;
  }

  .bracket {
    stroke: var(--link-1);
    stroke-width: 1.5;
  }
</style>

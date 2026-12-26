<script lang="ts">
  // Three pieces as points, layer after layer. Adding, they keep apart; replacing, each becomes a
  // mix of the three, then a mix of mixes, and they run together.
  import { Segmented } from '../../ui'
  import Dial from '../kit/Dial.svelte'
  import { num } from '../kit/format'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import Grid from '../vectors/Grid.svelte'
  import { LAYERS, spread, through } from './math'
  import type { TransformerModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: TransformerModel; words: Words } = $props()

  /** The pieces of the sum of the section before. */
  const names = $derived([words.sum[0], words.sum[1], words.sum[2]])
  const now = $derived(model.trail[model.layers])
  const merged = $derived(spread(now) < 0.1)
  /** Room for the longest way of both kinds, so the window stays put. */
  const all = [true, false].flatMap((replace) => through(LAYERS, replace).flat())
  const span = (n: 0 | 1) => [Math.min(0, ...all.map((p) => p[n])) - 0.6, Math.max(0, ...all.map((p) => p[n])) + 0.6] as const
  const viewOf = (box: Box) => {
    return new View(span(0), span(1), { left: 0, top: 4, width: box.width, height: Math.max(1, box.height - 8) }, true)
  }
</script>

<Plot label={words.layersPlane} controls>
  {#snippet children(box)}
    {@const v = viewOf(box)}
    <Grid view={v} />
    {#each names as name, i (i)}
      <Line d={model.trail.map((all, n) => `${n ? 'L' : 'M'}${v.sx(all[i][0])} ${v.sy(all[i][1])}`).join('')} tone={3} width={2.5} />
      {#each model.trail.slice(0, -1) as step, n (n)}
        <circle class="past" aria-hidden="true" cx={v.sx(step[i][0])} cy={v.sy(step[i][1])} r="3.5" />
      {/each}
      <circle class="now" aria-hidden="true" cx={v.sx(now[i][0])} cy={v.sy(now[i][1])} r="9" />
      {#if !merged}<Label x={v.sx(now[i][0]) + 14} y={v.sy(now[i][1]) + 5} text={name} tone={1} anchor="start" within={box.width} />{/if}
    {/each}
    {#if merged}<Label x={v.sx(now[0][0]) + 14} y={v.sy(now[0][1]) + 5} text={names.join(' = ')} tone={1} anchor="start" within={box.width} />{/if}
  {/snippet}
</Plot>

<div class="model-controls veiled">
  <Dial label={words.layers} text={num(model.layers, 0)} value={model.layers} min={0} max={LAYERS} step={1} tone={3} oninput={(n) => model.setLayers(n)} />
  <Segmented
    label={words.modeGroup}
    options={[
      { value: 'add', label: words.adds },
      { value: 'replace', label: words.replaces },
    ]}
    value={model.replace ? 'replace' : 'add'}
    onchange={(v) => model.setReplace(v === 'replace')}
  />
</div>

<style>
  .past {
    fill: var(--link-3);
  }

  .now {
    fill: var(--link-1);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }

  /* One line even at 360 px: the drawing keeps its room above. */
  .model-controls {
    flex-wrap: nowrap;
  }

  .model-controls :global(.dial) {
    flex: 1 1 80px;
  }
</style>

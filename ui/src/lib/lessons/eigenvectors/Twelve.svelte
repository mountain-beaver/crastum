<script lang="ts">
  // The opening: twelve directions under one move, again and again.
  import { num } from '../kit/format'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import Readout from '../kit/Readout.svelte'
  import Label from '../kit/Label.svelte'
  import Arrow from '../vectors/Arrow.svelte'
  import Grid from '../vectors/Grid.svelte'
  import { planeView } from '../vectors/plane'
  import { direction, STRONG, towards, TWELVE } from './math'
  import { OPENING, type EigenModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: EigenModel; words: Words } = $props()
  const at = $derived(model.play.at)
  const settled = $derived(model.guessed && at >= OPENING)
</script>

<Plot label={words.twelve}>
  {#snippet children(box)}
    {@const v = planeView(box, [-3, 3], [-2.9, 2.9])}
    <Grid view={v} />
    {#if settled}
      {@const end = towards(STRONG, 3.6)}
      <Line d="M{v.sx(-end[0])} {v.sy(-end[1])}L{v.sx(end[0])} {v.sy(end[1])}" tone={3} width={2} dashed />
      <Label x={v.sx(-end[0] * 0.62) + 10} y={v.sy(-end[1] * 0.62) + 18} text={words.strong} tone={3} anchor="start" within={box.width} />
    {/if}
    {#each TWELVE as start (start)}
      <Arrow view={v} step={direction(start, at, 2.4)} width={2.5} />
    {/each}
  {/snippet}
</Plot>
<Readout label={words.moves} value={num(Math.floor(at + 1e-6), 0)} />

<script lang="ts">
  // A minus λ times the identity: at the right λ the whole plane falls onto one line, and the arrows
  // that fall to zero are the eigenvectors.
  import Dial from '../kit/Dial.svelte'
  import { short } from '../kit/format'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import Readout from '../kit/Readout.svelte'
  import Figure from '../matrices/Figure.svelte'
  import { SQUARE } from '../matrices/math'
  import Arrow from '../vectors/Arrow.svelte'
  import Grid from '../vectors/Grid.svelte'
  import { planeView } from '../vectors/plane'
  import { towards } from './math'
  import { LAMBDA_MAX, type EigenModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: EigenModel; words: Words } = $props()
  const m = $derived(model.flat)
  const flat = $derived(model.determinant === 0)
  /** The arrows that go to zero stand at a right angle to the rows. */
  const zeroed = $derived((Math.atan2(-m.i[0], m.j[0]) * 180) / Math.PI)
  const formula = $derived(`(2 − ${short(model.lambda, 1)})² − 1`)
</script>

<Plot label={words.flattening} controls>
  {#snippet children(box)}
    {@const v = planeView(box, [-3.6, 3.6], [-2.6, 3.2])}
    <Grid view={v} i={m.i} j={m.j} moved />
    <Figure view={v} points={SQUARE} {m} />
    <Arrow view={v} step={m.i} width={3} />
    <Arrow view={v} step={m.j} width={3} />
    {#if flat}
      {@const end = towards(zeroed, 6)}
      <Line d="M{v.sx(-end[0])} {v.sy(-end[1])}L{v.sx(end[0])} {v.sy(end[1])}" tone={1} width={3} dashed />
      <Label x={v.sx(0)} y={v.sy(-2.55)} text={words.zeroed} tone={1} within={box.width} />
    {/if}
  {/snippet}
</Plot>
<!-- To the right of the corner: on a phone the diagonal lines run through it. -->
<Readout at="min(36%, 130px)" label={formula} value={short(model.determinant, 2)} tone={3} />

<div class="model-controls veiled">
  <Dial label="λ" text={short(model.lambda, 1)} value={model.lambda} min={0} max={LAMBDA_MAX} step={0.1} tone={3} oninput={(x) => model.tryNumber(x)} />
  {#if model.roots.length}
    <p class="found" aria-hidden="true">{[...model.roots].sort().map((r) => `λ = ${r}`).join(', ')}</p>
  {/if}
</div>

<style>
  .found {
    color: var(--link-3);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
    white-space: nowrap;
  }
</style>

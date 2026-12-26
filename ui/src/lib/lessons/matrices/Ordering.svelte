<script lang="ts">
  // Two moves in a row on the letter F: which one comes first decides where it ends up.
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import { Button } from '../../ui'
  import Arrow from '../vectors/Arrow.svelte'
  import Grid from '../vectors/Grid.svelte'
  import { apply, planeView } from '../vectors/plane'
  import Figure from './Figure.svelte'
  import { chain, FIGURE, WANTED } from './math'
  import Matrix from './Matrix.svelte'
  import type { MatrixModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: MatrixModel; words: Words } = $props()
  const m = $derived(model.shown)
  const target = chain(WANTED)
  /** The top left corner of the outline, where its name is written. */
  const corner = apply(target, [0.9, 1.5])
  /** The matrix is named by how many moves it holds. */
  const name = $derived(model.moves.length === 0 ? words.move : model.moves.length === 1 ? words.first : words.result)
</script>

<Plot label={words.ordering} controls>
  {#snippet children(box)}
    {@const v = planeView(box, [-3.6, 4.6], [-1.7, 3])}
    <Grid view={v} />
    <Grid view={v} i={m.i} j={m.j} moved />
    <Figure view={v} points={FIGURE} m={target} tone={3} ghost />
    <Label x={v.sx(corner[0]) - 8} y={v.sy(corner[1]) - 4} text={words.target} tone={3} anchor="end" within={box.width} />
    <Figure view={v} points={FIGURE} {m} />
    <Arrow view={v} step={m.i} tone={1} />
    <Arrow view={v} step={m.j} tone={2} />
  {/snippet}
</Plot>
<Matrix m={model.product} label={name} end />

<div class="model-controls veiled">
  <Button variant="primary" onclick={() => model.make('turn')}>{words.turn}</Button>
  <Button variant="primary" onclick={() => model.make('stretch')}>{words.stretch}</Button>
</div>

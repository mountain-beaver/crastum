<script lang="ts">
  import { short } from '../kit/format'
  import Spoken from '../kit/Spoken.svelte'
  import { START } from '../types'
  import { pair } from '../vectors/pair'
  import Columns from './Columns.svelte'
  import Guessing from './Guessing.svelte'
  import Mixing from './Mixing.svelte'
  import type { MatrixModel } from './model.svelte'
  import Ordering from './Ordering.svelte'
  import type { Words } from './words'

  let { model, words }: { model: MatrixModel; words: Words } = $props()

  const said = $derived.by(() => {
    switch (model.scene) {
      case START:
        return words.saidGuess({ spot: pair(model.spot), moved: model.guessed })
      case 'columns':
        return words.saidColumns({ i: pair(model.held.i), j: pair(model.held.j) })
      case 'mix':
        return words.saidMix({ x: short(model.across, 0), y: short(model.up, 0), end: pair(model.mixed) })
      case 'order':
        return words.saidOrder({ moves: model.moves.length, i: pair(model.product.i), j: pair(model.product.j) })
      case 'area':
        return words.saidArea({ i: pair(model.held.i), j: pair(model.held.j), area: short(model.area, 2) })
    }
  })
</script>

{#if model.scene === 'columns' || model.scene === 'area'}
  <Columns {model} {words} />
{:else if model.scene === 'mix'}
  <Mixing {model} {words} />
{:else if model.scene === 'order'}
  <Ordering {model} {words} />
{:else}
  <Guessing {model} {words} />
{/if}
<Spoken text={said} />

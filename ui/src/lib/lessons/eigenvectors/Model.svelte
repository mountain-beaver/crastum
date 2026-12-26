<script lang="ts">
  import { num, short } from '../kit/format'
  import Spoken from '../kit/Spoken.svelte'
  import { START } from '../types'
  import Flatten from './Flatten.svelte'
  import { turnBetween } from './math'
  import { OPENING, type EigenModel } from './model.svelte'
  import Repeat from './Repeat.svelte'
  import Search from './Search.svelte'
  import Turn from './Turn.svelte'
  import Twelve from './Twelve.svelte'
  import type { Words } from './words'

  let { model, words }: { model: EigenModel; words: Words } = $props()

  const said = $derived.by(() => {
    switch (model.scene) {
      case START:
        return model.play.running ? '' : words.saidTwelve({ moves: model.guessed ? OPENING : 0 })
      case 'find': {
        const stretch = model.stretched === null ? null : short(model.stretched, 1)
        return words.saidSearch({ angle: num(model.angle, 0), turned: num(Math.abs(turnBetween(model.v, model.image)), 0), stretch })
      }
      case 'compute':
        return words.saidFlat({ lambda: short(model.lambda, 1), det: short(model.determinant, 2), flat: model.determinant === 0 })
      case 'repeat':
        return words.saidRepeat({ from: num(model.from, 0), moves: model.count, away: short(model.off, 1) })
      case 'turn':
        return words.saidTurn({ turn: num(model.turn, 0), keeps: model.turn % 180 === 0 })
    }
  })
</script>

{#if model.scene === 'find'}
  <Search {model} {words} />
{:else if model.scene === 'compute'}
  <Flatten {model} {words} />
{:else if model.scene === 'repeat'}
  <Repeat {model} {words} />
{:else if model.scene === 'turn'}
  <Turn {model} {words} />
{:else}
  <Twelve {model} {words} />
{/if}
<Spoken text={said} />

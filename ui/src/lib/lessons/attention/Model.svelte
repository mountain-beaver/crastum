<script lang="ts">
  import { short } from '../kit/format'
  import Spoken from '../kit/Spoken.svelte'
  import { pair } from '../vectors/pair'
  import Column from './Column.svelte'
  import Grid from './Grid.svelte'
  import Match from './Match.svelte'
  import type { AttentionModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: AttentionModel; words: Words } = $props()

  const sentence = $derived(model.ending === 'small' ? [...words.sentence.slice(0, -1), words.small] : words.sentence)
  const listed = (names: readonly string[], shares: readonly number[]) => names.map((n, i) => `${n} ${short(shares[i] / 100)}`).join(', ')

  const said = $derived.by(() => {
    switch (model.scene) {
      case 'ask':
      case 'score':
        return words.saidAsk({ q: pair(model.q), list: listed(words.names, model.shares), a: short(model.mix[0], 1), b: short(model.mix[1], 1) })
      case 'later':
        return words.saidGrid({ word: sentence[model.word], list: listed(sentence, model.seen) })
      default:
        return model.scene === 'start' && !model.guessed ? '' : words.saidRow({ word: sentence[model.word], list: listed(sentence, model.taken) })
    }
  })
</script>

{#if model.scene === 'ask' || model.scene === 'score'}
  <Match {model} {words} />
{:else if model.scene === 'later'}
  <Grid {model} {words} {sentence} />
{:else}
  <Column {model} {words} {sentence} />
{/if}
<Spoken text={said} />

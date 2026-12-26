<script lang="ts">
  import { num, short } from '../kit/format'
  import Spoken from '../kit/Spoken.svelte'
  import { START } from '../types'
  import { pair } from '../vectors/pair'
  import Layers from './Layers.svelte'
  import Library from './Library.svelte'
  import Loop from './Loop.svelte'
  import { apart, cheeseShare, endOf, ORDERS, ranked } from './math'
  import type { TransformerModel } from './model.svelte'
  import Opening from './Opening.svelte'
  import Order from './Order.svelte'
  import Pairs from './Pairs.svelte'
  import { sentence, type Words } from './words'

  let { model, words }: { model: TransformerModel; words: Words } = $props()

  const said = $derived.by(() => {
    switch (model.scene) {
      case START:
        return ''
      case 'loop': {
        const list = ranked(model.run.next).slice(0, 3).map((w) => `${words.pieces[w]} ${short(model.run.next[w] / 100)}`)
        return words.saidRun({ text: sentence(words.pieces, model.text), list: list.join(', ') })
      }
      case 'order': {
        const [a, b] = ORDERS.map((o) => endOf(o, model.placed))
        return words.saidOrder({ a: pair(a), b: pair(b), same: apart(a, b) < 1e-6 ? words.same : words.different })
      }
      case 'add':
        return words.saidLayers({ n: num(model.layers, 0), list: model.trail[model.layers].map((v) => pair(v)).join(', ') })
      case 'grow':
        return words.saidPairs({ n: num(model.length, 0), pairs: num(model.pairs, 0) })
      case 'likely': {
        const share = cheeseShare(model.tales, model.books)
        return words.saidLibrary({ cheese: num(share, 2), rock: num(1 - share, 2) })
      }
    }
  })
</script>

{#if model.scene === 'loop'}
  <Loop {model} {words} />
{:else if model.scene === 'order'}
  <Order {model} {words} />
{:else if model.scene === 'add'}
  <Layers {model} {words} />
{:else if model.scene === 'grow'}
  <Pairs {model} {words} />
{:else if model.scene === 'likely'}
  <Library {model} {words} />
{:else}
  <Opening {model} {words} />
{/if}
<Spoken text={said} />

<script lang="ts">
  import { num } from '../kit/format'
  import Spoken from '../kit/Spoken.svelte'
  import DiceTable from './DiceTable.svelte'
  import LuckBar from './LuckBar.svelte'
  import type { ChanceModel } from './model.svelte'
  import Records from './Records.svelte'
  import ShareChart from './ShareChart.svelte'
  import Square from './Square.svelte'
  import Tries from './Tries.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ChanceModel; words: Words } = $props()

  const said = $derived.by(() => {
    switch (model.scene) {
      case 'share':
        return model.play.running ? '' : words.saidShare(num(model.shown, 0), model.shown, num(model.share, 2))
      case 'drown':
        return words.saidBar(num(model.tosses, 0), num(model.lead, 0), num(model.headShare, 3))
      case 'grid':
        return words.saidGrid(model.marked.size)
      case 'area':
        return words.saidSquare(num(model.a, 2), num(model.b, 2), num(model.both, 2))
      case 'atleast':
        return words.saidTries(num(model.rolls, 0), num(model.once, 2))
      default:
        return words.saidRecords(model.revealed)
    }
  })
</script>

{#if model.scene === 'share'}
  <ShareChart {model} {words} />
{:else if model.scene === 'drown'}
  <LuckBar {model} {words} />
{:else if model.scene === 'grid'}
  <DiceTable {model} {words} />
{:else if model.scene === 'area'}
  <Square {model} {words} />
{:else if model.scene === 'atleast'}
  <Tries {model} {words} />
{:else}
  <Records {model} {words} />
{/if}
<Spoken text={said} />

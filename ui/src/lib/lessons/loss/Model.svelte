<script lang="ts">
  import { short } from '../kit/format'
  import Readout from '../kit/Readout.svelte'
  import Spoken from '../kit/Spoken.svelte'
  import KnobCurve from './KnobCurve.svelte'
  import type { LossModel } from './model.svelte'
  import NumberLine from './NumberLine.svelte'
  import type { Words } from './words'

  let { model, words }: { model: LossModel; words: Words } = $props()
  const scene = $derived(model.scene)

  const said = $derived.by(() => {
    if (scene === 'square' || scene === 'knob') return words.saidSquares(short(model.p, 0), short(model.squares, 0))
    if (scene === 'length') return words.saidLengths(short(model.p, 0), short(model.lengths, 0))
    if (scene === 'wild') return words.saidWild(short(model.far, 0), short(model.mean, 1), short(model.median, 1))
    return ''
  })
</script>

{#if scene === 'knob'}<KnobCurve {model} {words} />{:else}<NumberLine {model} {words} />{/if}
<!-- Over the curve the middle of the top is the empty place. -->
{#if scene === 'square' || scene === 'knob'}
  <Readout label={scene === 'knob' ? words.loss : words.squares} value={short(model.squares, 0)} tone={2} at={scene === 'knob' ? '44%' : undefined} />
{:else if scene === 'wild'}
  <Readout label={words.bestBySquares} value={short(model.mean, 1)} tone={2} />
  <Readout label={words.bestByLengths} value={short(model.median, 1)} tone={3} at="56%" />
{:else if scene === 'length'}
  <Readout label={words.lengths} value={short(model.lengths, 0)} tone={3} />
{/if}
<Spoken text={said} />

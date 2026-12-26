<script lang="ts">
  import { Button } from '../../ui'
  import Dial from '../kit/Dial.svelte'
  import { num, short } from '../kit/format'
  import Readout from '../kit/Readout.svelte'
  import Spoken from '../kit/Spoken.svelte'
  import { START } from '../types'
  import AgePlot from './AgePlot.svelte'
  import { at, realHeight } from './math'
  import { AGE_MAX, AGE_MIN, B_MAX, B_MIN, K_MAX, type LineModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: LineModel; words: Words } = $props()

  const scene = $derived(model.scene)
  const moved = $derived(scene === 'best' && model.touched)

  const said = $derived.by(() => {
    const { line, age } = model
    if (scene === 'lay') return words.saidSum(num(model.sum, 0))
    if (scene === 'knobs') return words.saidKnobs(short(line.k, 1), short(line.b))
    if (scene === 'best') return words.saidBest(num(line.k, 1))
    if (scene === 'beyond') return words.saidAge(String(age), num(at(line, age), 0), num(realHeight(age), 0))
    return ''
  })
</script>

<AgePlot {model} {words} />
{#if scene === 'lay'}
  <Readout label={words.sum} value={num(model.sum, 0)} tone={1} below />
{:else if scene === 'best'}
  <Readout label={words.bestSlope} value={words.perYear(num(model.line.k, 1))} tone={2} below />
{:else if scene === 'beyond'}
  <Readout label={words.missAt} value={words.cm(num(Math.abs(at(model.line, model.age) - realHeight(model.age)), 0))} tone={1} below />
{/if}
<Spoken text={said} />

<div class="model-controls" class:veiled={scene === 'knobs' || scene === 'beyond'}>
  {#if scene === 'knobs'}
    <Dial label={words.slopeDial} text={words.perYear(short(model.own.k, 1))} value={model.own.k} min={0} max={K_MAX} step={0.5} tone={2} oninput={(k) => model.setKnobs(k, model.own.b)} />
    <Dial label={words.interceptDial} text={words.cm(short(model.own.b))} value={model.own.b} min={B_MIN} max={B_MAX} step={2} tone={3} oninput={(b) => model.setKnobs(model.own.k, b)} />
  {:else if scene === 'beyond'}
    <Dial label={words.age} text={words.years(model.age)} value={model.age} min={AGE_MIN} max={AGE_MAX} step={1} oninput={(a) => model.setAge(a)} onchange={() => model.rest()} />
  {:else if moved && scene !== START}
    <Button onclick={() => model.putBack()}>{words.putBack}</Button>
  {/if}
</div>

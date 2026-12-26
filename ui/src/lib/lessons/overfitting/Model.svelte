<script lang="ts">
  import { Button } from '../../ui'
  import Dial from '../kit/Dial.svelte'
  import { num } from '../kit/format'
  import Readout from '../kit/Readout.svelte'
  import Spoken from '../kit/Spoken.svelte'
  import { START } from '../types'
  import ErrorChart from './ErrorChart.svelte'
  import Flight from './Flight.svelte'
  import { BASE, TOP } from './math'
  import { COUNT_MAX, COUNT_STEP, type CurveModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: CurveModel; words: Words } = $props()

  const scene = $derived(model.scene)
  const metres = (v: number) => words.metres(num(v, 2))
  const compared = $derived((scene === 'new' && model.shown) || scene === 'curves' || scene === 'more')

  const said = $derived.by(() => {
    if (scene === START) return ''
    if (scene === 'peek') return words.saidFive(model.degree, num(model.missFive, 2))
    return compared
      ? words.saidBoth(model.degree, num(model.missKnown, 2), num(model.missNew, 2))
      : words.saidCurve(model.degree, num(model.missKnown, 2))
  })
</script>

{#if scene === 'curves'}<ErrorChart {model} {words} />{:else}<Flight {model} {words} />{/if}

{#if scene === 'peek'}
  <Readout label={words.onFive} value={metres(model.missFive)} tone={3} below />
  {#if model.done}<Readout label={words.onFresh} value={metres(model.missNew)} at="56%" below />{/if}
{:else if scene !== START}
  <Readout label={words.onKnown} value={metres(model.missKnown)} tone={1} below />
  {#if compared}<Readout label={words.onNew} value={metres(model.missNew)} tone={3} at="56%" below />{/if}
{/if}
<Spoken text={said} />

<div class="model-controls veiled">
  {#if scene !== START}
    <Dial label={words.degree} text={String(model.degree)} value={model.degree} min={1} max={TOP} step={1} tone={2} oninput={(d) => model.setDegree(d)} onchange={() => model.rest()} />
    {#if scene === 'new'}
      <!-- One button for both ways, so the focus never loses its place. -->
      <Button variant={model.shown ? 'secondary' : 'primary'} onclick={() => model.toggleNew()}>{model.shown ? words.hideNew : words.showNew}</Button>
    {:else if scene === 'more'}
      <Dial label={words.count} text={String(model.count)} value={model.count} min={BASE} max={COUNT_MAX} step={COUNT_STEP} tone={1} oninput={(n) => model.setCount(n)} onchange={() => model.rest()} />
    {/if}
  {/if}
</div>

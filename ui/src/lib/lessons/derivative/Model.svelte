<script lang="ts">
  import Dial from '../kit/Dial.svelte'
  import { num, short } from '../kit/format'
  import Readout from '../kit/Readout.svelte'
  import Spoken from '../kit/Spoken.svelte'
  import { START } from '../types'
  import CornerPlot from './CornerPlot.svelte'
  import { AT, TRAIN } from './math'
  import type { SlopeModel } from './model.svelte'
  import TrainPlot from './TrainPlot.svelte'
  import WavePlot from './WavePlot.svelte'
  import type { Words } from './words'

  let { model, words }: { model: SlopeModel; words: Words } = $props()

  const said = $derived.by(() => {
    const slope = num(model.slope, 2)
    switch (model.scene) {
      case START:
        return words.saidLine(num(model.slope, 1))
      case 'secant':
        return words.saidSecant(short(model.h, 2), short(TRAIN.f(AT + model.h) - TRAIN.f(AT), 2), slope)
      case 'zoom':
        return words.saidZoom(num(model.times, 0))
      case 'trace':
        return words.saidTrace(short(model.x, 2), slope)
      case 'corner':
        return words.saidCorner(model.c < 0 ? 'left' : 'right', slope)
    }
  })
  const digits = $derived(model.scene === START || model.scene === 'corner' ? 1 : 2)
</script>

<Readout
  label={model.scene === START && model.guessed === null ? words.speed : words.slope}
  value={model.scene === START ? `${num(model.slope, digits)} ${words.perSecond}` : num(model.slope, digits)}
  tone={3}
  below={model.scene === START || model.scene === 'secant' || model.scene === 'zoom'}
  at={model.scene === 'trace' ? '58%' : model.scene === 'corner' ? 'calc(50% + 14px)' : undefined}
/>
{#if model.scene === 'trace'}<WavePlot {model} {words} />{:else if model.scene === 'corner'}<CornerPlot {model} {words} />{:else}<TrainPlot {model} {words} />{/if}
<Spoken text={said} />

<div class="model-controls" class:veiled={model.scene === 'zoom' || model.scene === 'corner'}>
  {#if model.scene === 'zoom' || model.scene === 'corner'}
    <Dial label={words.zoom} text={words.times(num(model.times, 0))} value={model.power.value} min={0} max={1} step={0.01} oninput={(p) => model.magnify(p)} />
  {/if}
</div>

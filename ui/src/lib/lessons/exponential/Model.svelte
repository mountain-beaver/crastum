<script lang="ts">
  import Dial from '../kit/Dial.svelte'
  import { num, short } from '../kit/format'
  import Readout from '../kit/Readout.svelte'
  import Spoken from '../kit/Spoken.svelte'
  import { START } from '../types'
  import BasePlot from './BasePlot.svelte'
  import LogPlot from './LogPlot.svelte'
  import { covered, doubled, FULL_DAY, log2, slopePerHeight, STEPS_PER_DAY } from './math'
  import { BASE_MAX, BASE_MIN, type ExponentialModel } from './model.svelte'
  import PondPlot from './PondPlot.svelte'
  import RacePlot from './RacePlot.svelte'
  import RulerPlot from './RulerPlot.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ExponentialModel; words: Words } = $props()
  const scene = $derived(model.scene)

  const said = $derived.by(() => {
    switch (scene) {
      case START:
        return model.guessed === null ? words.saidHidden(short(model.day)) : words.saidPond(short(model.day), model.day >= FULL_DAY ? words.all : `1/${short(1 / covered(model.day), 0)}`)
      case 'race':
        return words.saidRace(short(model.race), short(doubled(model.race)), short(model.gain * model.race))
      case 'log':
        return words.saidLog(short(model.amount), short(log2(model.amount)))
      case 'ruler':
        return words.saidRuler(short(model.factor))
      case 'base':
        return words.saidBase(num(model.base, 2), num(slopePerHeight(model.base), 2))
    }
  })
</script>

{#if scene === 'race'}
  <Readout label={words.doubling} value={short(doubled(model.race))} tone={3} />
  <Readout label={words.line(short(model.gain))} value={short(model.gain * model.race)} tone={2} at="54%" />
  <RacePlot {model} {words} />
{:else if scene === 'log'}
  <Readout label={words.logOf(short(model.amount))} value={num(log2(model.amount), 2)} tone={1} />
  <LogPlot {model} {words} />
{:else if scene === 'ruler'}
  <Readout label={words.times} value="× {short(model.factor)}" tone={3} />
  <RulerPlot {model} {words} />
{:else if scene === 'base'}
  <Readout label={words.ratio} value={num(slopePerHeight(model.base), 2)} tone={2} />
  <BasePlot {model} {words} />
{:else}
  <PondPlot {model} {words} />
{/if}
<Spoken text={said} />

{#if scene === 'race'}
  <div class="model-controls veiled">
    <Dial label={words.stride} text="+ {short(model.gain)}" value={model.step} min={0} max={STEPS_PER_DAY.length - 1} step={1} tone={2} oninput={(v) => model.pace(v)} />
  </div>
{:else if scene === 'base'}
  <div class="model-controls veiled">
    <Dial label={words.baseDial} text={num(model.base, 2)} value={model.base} min={BASE_MIN} max={BASE_MAX} step={0.01} tone={3} oninput={(v) => model.tune(v)} onchange={() => model.fix()} />
  </div>
{/if}

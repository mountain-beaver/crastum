<script lang="ts">
  import { Button } from '../../ui'
  import Dial from '../kit/Dial.svelte'
  import { short } from '../kit/format'
  import Readout from '../kit/Readout.svelte'
  import Spoken from '../kit/Spoken.svelte'
  import { START } from '../types'
  import CirclePlot from './CirclePlot.svelte'
  import { added, inside, ruleOf, wayBack } from './format'
  import HillPlot from './HillPlot.svelte'
  import { answers, changed, forward, hill, PAIR, STEPS, type Step } from './math'
  import { ADD_MAX, type FunctionModel } from './model.svelte'
  import ShiftPlot from './ShiftPlot.svelte'
  import UndoPlot from './UndoPlot.svelte'
  import type { Words } from './words'

  let { model, words }: { model: FunctionModel; words: Words } = $props()
  const scene = $derived(model.scene)
  const output = $derived(forward(model.input))
  /** Right of the vertical axis, where no curve reaches. */
  const AT = 'calc(40% + 14px)'

  const said = $derived.by(() => {
    switch (scene) {
      case START:
        return words.saidStart(model.guessed)
      case 'record':
        return words.saidRecord(short(model.x), short(hill(model.x)))
      case 'shift':
        return words.saidShift(ruleOf(model.inner, model.outer), short(model.probe), short(changed(model.inner, model.outer)(model.probe)))
      case 'single':
        return words.saidSingle(short(model.at), short(answers(model.at, model.cut).length), short(model.cut))
      case 'undo':
        return words.saidUndo(short(model.input), short(output), wayBack(model.chain, output))
    }
  })
</script>

{#if scene === START}
  <Readout label={words.rule} value={model.guessed ? 'f(x − 2)' : '4 − x²'} tone={3} at={AT} />
{:else if scene === 'record'}
  <Readout label="{words.rule}: 4 − x²" value="f({short(model.x)}) = {short(hill(model.x))}" tone={2} at={AT} />
{:else if scene === 'shift'}
  <Readout label="g(x) = {ruleOf(model.inner, model.outer)}" value="g({short(model.probe)}) = {short(changed(model.inner, model.outer)(model.probe))}" tone={3} at={AT} />
{:else if scene === 'single'}
  <Readout label={words.answersHere} value={short(answers(model.at, model.cut).length)} tone={2} />
{/if}

{#if scene === 'single'}
  <CirclePlot {model} {words} />
{:else if scene === 'undo'}
  <UndoPlot {model} {words} />
{:else if scene === 'shift'}
  <ShiftPlot {model} {words} />
{:else}
  <HillPlot {model} {words} />
{/if}
<Spoken text={said} />

{#if scene === 'record'}
  <div class="model-controls">
    <p class="count">{words.found(short(model.found.length), short(PAIR.length))}</p>
  </div>
{:else if scene === 'shift'}
  <div class="model-controls veiled pair">
    <Dial label={words.inside} text={inside(model.inner)} value={model.inner} min={-ADD_MAX} max={ADD_MAX} step={1} tone={1} oninput={(v) => model.change(v, model.outer)} />
    <Dial label={words.outside} text={added(model.outer)} value={model.outer} min={-ADD_MAX} max={ADD_MAX} step={1} tone={2} oninput={(v) => model.change(model.inner, v)} />
  </div>
{:else if scene === 'undo'}
  <div class="model-controls solid">
    <p class="way" aria-hidden="true">{words.wayBack(short(output))}: <strong>{wayBack(model.chain, output)}</strong></p>
    <div class="steps" role="group" aria-label={words.stepsGroup}>
      {#each Object.keys(STEPS) as Step[] as step (step)}
        <Button aria-label={words.steps[step]} data-testid="step-{step}" onclick={() => model.press(step)}>{STEPS[step].sign}</Button>
      {/each}
    </div>
  </div>
{/if}

<style>
  /* The line of the graph runs under the text of the way back. */
  .solid {
    background: var(--surface-sunken);
  }

  /* Two short sliders stay side by side, also in a narrow column of a zoomed page. */
  .pair :global(.dial) {
    flex-basis: 110px;
  }

  .count {
    color: var(--text-muted);
    font-size: var(--text-small);
    font-variant-numeric: tabular-nums;
  }

  .way {
    flex-basis: 100%;
    color: var(--text-muted);
    font-size: var(--text-small);
    font-variant-numeric: tabular-nums;
  }

  strong {
    color: var(--text-strong);
    font-weight: var(--weight-medium);
    white-space: nowrap;
  }

  .steps {
    display: flex;
    gap: var(--space-2);
  }

  .steps :global(button) {
    min-width: 56px;
    background: var(--surface-raised);
  }

  @media (pointer: coarse) {
    .steps :global(button) {
      min-height: var(--hit);
    }
  }
</style>

<script lang="ts">
  import '../kit/kit.css'
  import { Button } from '../../ui'
  import Dial from '../kit/Dial.svelte'
  import { short } from '../kit/format'
  import Readout from '../kit/Readout.svelte'
  import Spoken from '../kit/Spoken.svelte'
  import { START } from '../types'
  import { chainOf } from './chain'
  import Layers from './Layers.svelte'
  import { AREA_RATE, FACTORS } from './math'
  import { W_MAX, W_MIN, X_MAX, type ChainModel } from './model.svelte'
  import Rulers from './Rulers.svelte'
  import Square from './Square.svelte'
  import type { Words } from './words'

  let { model, words }: { model: ChainModel; words: Words } = $props()
  const scene = $derived(model.scene)
  const chain = $derived(scene === 'rates' || scene === 'place' || scene === 'longer' ? chainOf(model) : null)

  const said = $derived.by(() => {
    if (scene === START) return words.saidSquare(model.guessed)
    if (scene === 'layers') return words.saidLayers(short(model.w, 2), short(model.arrives, 3))
    return words.saidChain(chain!.rows.map((r) => ({ name: r.rule, step: short(r.step, 2) })))
  })
</script>

{#if scene === START}
  <Readout label={words.areaRate} value={model.guessed ? `${short(AREA_RATE)} ${words.perSecond}` : '?'} tone={3} />
  <Square {model} {words} />
{:else if scene === 'layers'}
  <Readout label={words.arrives} value={words.times(short(model.arrives, model.arrives < 0.1 ? 3 : 2))} tone={3} />
  <Readout label={words.found} value={words.ofTwo(model.found.filter(Boolean).length)} at="58%" />
  <Layers {model} {words} />
{:else}
  {#if scene === 'rates'}
    <Readout label={'dy : dx'} value={short(model.rate, 2)} tone={3} />
  {/if}
  <Rulers {model} {words} chain={chain!} />
{/if}
<Spoken text={said} />

{#if scene === 'rates'}
  <div class="model-controls veiled pair">
    <Dial label={words.linkU} text={words.times(short(model.a))} value={FACTORS.indexOf(model.a as (typeof FACTORS)[number])} min={0} max={FACTORS.length - 1} step={1} tone={2} oninput={(i) => model.factor('a', i)} />
    <Dial label={words.linkY} text={words.times(short(model.b))} value={FACTORS.indexOf(model.b as (typeof FACTORS)[number])} min={0} max={FACTORS.length - 1} step={1} tone={3} oninput={(i) => model.factor('b', i)} />
  </div>
{:else if scene === 'place'}
  <div class="model-controls veiled">
    <Dial label={words.dialX} text={short(model.x, 1)} value={model.x} min={0} max={X_MAX} step={0.1} tone={1} oninput={(v) => model.move(v)} onchange={() => model.settle()} />
  </div>
{:else if scene === 'longer'}
  <div class="model-controls links" role="group" aria-label={words.linkGroup}>
    {#each model.links as factor, i (i)}
      {@const name = ['u', 'v', 'y'][i]}
      <Button aria-label={words.linkButton(name, short(factor))} data-testid="link-{i}" onclick={() => model.cycle(i)}>{name}: {words.times(short(factor))}</Button>
    {/each}
  </div>
{:else if scene === 'layers'}
  <div class="model-controls veiled">
    <Dial label={words.factorDial} text={words.times(short(model.w, 2))} value={model.w} min={W_MIN} max={W_MAX} step={0.01} tone={2} oninput={(v) => model.weigh(v)} onchange={() => model.settle()} />
  </div>
{/if}

<style>
  /* Two short sliders stay side by side, also in a narrow column of a zoomed page. */
  .pair :global(.dial) {
    flex-basis: 110px;
  }

  .links {
    flex-wrap: nowrap;
    justify-content: center;
    gap: var(--space-3);
  }

  .links :global(button) {
    min-width: 92px;
    background: var(--surface-raised);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  @media (pointer: coarse) {
    .links :global(button) {
      min-height: var(--hit);
    }
  }
</style>

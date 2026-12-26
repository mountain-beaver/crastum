<script lang="ts">
  import { Button } from '../../ui'
  import Dial from '../kit/Dial.svelte'
  import { num, short } from '../kit/format'
  import Spoken from '../kit/Spoken.svelte'
  import { START } from '../types'
  import Bars from './Bars.svelte'
  import { TEMPERATURES, type SoftmaxModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: SoftmaxModel; words: Words } = $props()

  let controls = $state(0)
  const shifting = $derived(model.scene === 'shares' || model.scene === 'difference')
  const heated = $derived(model.scene === 'temperature' || model.scene === 'draw')
  const extra = $derived(model.scene === START ? 0 : Math.max(0, controls - 82))
  const step = $derived(TEMPERATURES.indexOf(model.t))
  const stuck = $derived(!model.canRaise || !model.canLower)

  const said = $derived.by(() => {
    if (model.added.value % 1) return ''
    if (model.scene === 'draw' && model.counts) {
      return words.saidDrawn(model.counts.map((n, i) => words.came(words.next[i], n)).join(', '))
    }
    const list = model.shown.map((s, i) => words.one(words.next[i], short(s, 1), words.percent(num(model.shares[i] * 100, 1)))).join('; ')
    return model.scene === 'difference' ? `${words.saidScores(list)} ${words.saidRatio(num(model.ratio, 2))}` : words.saidScores(list)
  })
</script>

<Bars {model} {words} {extra} />
<Spoken text={said} />

{#if model.scene !== START}
  <div class="model-controls" class:veiled={heated} class:drawing={model.scene === 'draw'} bind:clientHeight={controls}>
    {#if shifting}
      <Button aria-disabled={model.canLower ? undefined : 'true'} onclick={() => model.shift(-1)}>{words.lower}</Button>
      <Button aria-disabled={model.canRaise ? undefined : 'true'} onclick={() => model.shift(1)}>{words.raise}</Button>
      {#if stuck}<p class="edge">{words.edge}</p>{/if}
    {/if}
    {#if heated}
      <Dial
        label={model.scene === 'draw' ? words.heat : words.temperature}
        text={short(model.t, 2)}
        value={step}
        min={0}
        max={TEMPERATURES.length - 1}
        step={1}
        tone={3}
        oninput={(i) => model.setTemperature(TEMPERATURES[i])}
      />
    {/if}
    {#if model.scene === 'draw'}
      <Button variant="primary" onclick={() => model.draw()}>{words.draw}</Button>
      <Button onclick={() => model.takeTop()}>{words.top}</Button>
    {/if}
  </div>
{/if}

<style>
  /* The slider gives way to the two buttons, so that all three stay in one line on a phone. */
  .model-controls :global(.dial) {
    flex-basis: 96px;
  }

  .model-controls :global(.btn[aria-disabled]) {
    opacity: 0.45;
    cursor: default;
  }

  .edge {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  @media (max-width: 1099px) {
    .model-controls {
      column-gap: var(--space-2);
    }

    .drawing :global(.btn) {
      padding-inline: var(--space-2);
    }
  }
</style>

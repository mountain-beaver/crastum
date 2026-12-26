<script lang="ts">
  import { Button } from '../../ui'
  import Dial from '../kit/Dial.svelte'
  import { num, short } from '../kit/format'
  import Spoken from '../kit/Spoken.svelte'
  import { START } from '../types'
  import LossCurve from './LossCurve.svelte'
  import LossMap from './LossMap.svelte'
  import { ETA_MAP_MAX, ETA_MAX, type DescentModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: DescentModel; words: Words } = $props()
  const mapped = $derived(model.scene === 'map')
  const dial = $derived(model.scene === 'size' || mapped)

  const said = $derived.by(() => {
    if (model.scene === START && model.fog.value > 0) return words.fog
    if (model.play.running) return ''
    if (mapped) return words.saidMap({ a: short(model.spot[0], 1), b: short(model.spot[1], 1), steps: model.step })
    if (model.escaped) return words.saidGone(model.step)
    return words.said({ w: num(model.here, 1), slope: num(model.slope, 1), steps: model.step })
  })
</script>

{#if mapped}<LossMap {model} {words} />{:else}<LossCurve {model} {words} />{/if}
<Spoken text={said} />

<div class="model-controls" class:veiled={dial}>
  {#if model.scene !== START}
    {#if dial}
      <Dial
        label={words.size}
        text={num(model.eta, 2)}
        value={model.eta}
        min={0.02}
        max={mapped ? ETA_MAP_MAX : ETA_MAX}
        step={mapped ? 0.01 : 0.02}
        tone={3}
        oninput={(v) => model.setEta(v)}
        onchange={() => model.run()}
      />
    {/if}
    {#if model.scene === 'rule'}
      <Button variant="primary" onclick={() => model.stepOnce()}>{words.stepButton}</Button>
    {:else}
      <Button variant="primary" onclick={() => model.run()}>{words.run}</Button>
    {/if}
    {#if model.ran}
      <p class="count" aria-hidden="true">
        {words.steps} <strong>{model.step}</strong>
        {#if model.escaped}<span>{words.gone}</span>{/if}
      </p>
    {/if}
  {/if}
</div>

<style>
  .count {
    display: flex;
    gap: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-small);
    white-space: nowrap;
  }

  strong {
    min-width: 2ch;
    color: var(--text-strong);
    font-weight: var(--weight-medium);
    font-variant-numeric: tabular-nums;
  }

  span {
    color: var(--danger);
  }

  /* No room beside the slider: the count goes to the top, left of the vertical axis, so that
     nothing moves under a finger when it appears. */
  @media (max-width: 1099px) {
    .count {
      position: absolute;
      right: calc(50% + 10px);
      bottom: calc(var(--stage-h) - 26px);
    }
  }
</style>

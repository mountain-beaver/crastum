<script lang="ts">
  import { Button } from '../../ui'
  import Dial from '../kit/Dial.svelte'
  import { num } from '../kit/format'
  import Readout from '../kit/Readout.svelte'
  import Spoken from '../kit/Spoken.svelte'
  import { START } from '../types'
  import Crowd from './Crowd.svelte'
  import { ERROR_MAX, RARE_MAX, type BayesModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: BayesModel; words: Words } = $props()

  let controls = $state(0)
  const extra = $derived(model.scene === START ? 0 : Math.max(0, controls - 82))
  const knobs = $derived(model.knobs)
  /** A very small share must not read as nothing. */
  const share = (p: number) => num(p, p > 0 && p < 0.01 ? 3 : 2)

  const said = $derived.by(() => {
    const c = model.counts
    if (!model.tested) return words.saidCrowd(num(c.sick, 0))
    if (model.scene === 'reverse') return words.saidBoth(share(model.catches), share(model.after))
    if (model.twice) {
      const s = model.second
      return words.saidTwice(num(s.found + s.false, 0), num(s.found, 0), num(s.false, 0), share(model.afterTwo))
    }
    return words.saidTested(num(model.positive, 0), num(c.found, 0), num(c.false, 0), share(model.after))
  })
</script>

{#if model.scene === 'reverse'}
  <!-- The two questions are their own numbers; the pressed one shows who it is divided by. -->
  <div class="shares" role="group" aria-label={words.baseGroup}>
    <button type="button" class="tone-1" aria-pressed={model.base === 'have'} onclick={() => model.choose('have')}>
      <span>{words.finds}</span> <strong>{share(model.catches)}</strong>
    </button>
    <button type="button" class="tone-3" aria-pressed={model.base === 'positive'} onclick={() => model.choose('positive')}>
      <span>{words.real}</span> <strong>{share(model.after)}</strong>
    </button>
  </div>
{:else}
  <Readout
    label={model.twice ? words.realTwice : words.real}
    value={model.tested ? share(model.twice ? model.afterTwo : model.after) : '?'}
    tone={3}
  />
{/if}

<!-- The one action of a scene, out of the way of the dots; first for the keyboard. -->
{#if model.scene === 'crowd' || model.scene === 'again'}
  <div class="act">
    <Button variant="primary" size="sm" onclick={() => (model.scene === 'crowd' ? model.test() : model.retest())}>
      {model.scene === 'crowd' ? (model.tested ? words.gather : words.test) : model.twice ? words.undo : words.retest}
    </Button>
  </div>
{/if}

<Crowd {model} {words} {extra} />
<Spoken text={said} />

{#if model.scene !== START}
  <div class="model-controls veiled" bind:clientHeight={controls}>
    <Dial label={words.rare} text={num(knobs.rare, 0)} value={knobs.rare} min={1} max={RARE_MAX} step={1} tone={1} oninput={(rare) => model.turn({ rare })} />
    {#if model.scene !== 'again'}
      <Dial label={words.miss} text={words.percent(num(knobs.miss, 0))} value={knobs.miss} min={0} max={ERROR_MAX} step={1} oninput={(miss) => model.turn({ miss })} />
      <Dial label={words.alarm} text={words.percent(num(knobs.alarm, 0))} value={knobs.alarm} min={0} max={ERROR_MAX} step={1} tone={2} oninput={(alarm) => model.turn({ alarm })} />
    {/if}
  </div>
{/if}

<style>
  .act {
    position: absolute;
    top: var(--space-6);
    right: var(--space-6);
    z-index: 1;
  }

  /* Three sliders side by side even in a narrow column. */
  .model-controls :global(.dial) {
    flex-basis: 88px;
  }

  .shares {
    position: absolute;
    top: var(--space-5);
    left: var(--space-6);
    z-index: 1;
    display: flex;
    gap: var(--space-3);
  }

  .shares button {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    padding: var(--space-1) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    background: transparent;
    cursor: pointer;
  }

  .shares button[aria-pressed='true'] {
    border-color: var(--tone);
    background: var(--surface-raised);
  }

  .shares button:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 2px;
  }

  .shares span {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .shares strong {
    color: var(--tone);
    font-size: 30px;
    font-weight: var(--weight-medium);
    line-height: 1.15;
    font-variant-numeric: tabular-nums;
  }

  @media (hover: hover) {
    .shares button:hover {
      border-color: var(--line-strong);
    }

    .shares button[aria-pressed='true']:hover {
      border-color: var(--tone);
    }
  }

  @media (max-width: 1099px) {
    .act {
      top: var(--space-2);
      right: var(--page-gutter);
    }

    .shares {
      top: var(--space-1);
      left: var(--page-gutter);
    }

    .shares strong {
      font-size: 22px;
    }
  }
</style>

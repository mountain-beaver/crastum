<script lang="ts">
  // The numbers above the plane: the sum written out, how many points are right, and the switch of
  // the bend. It keeps one height, so the drawing under it never moves within a section.
  import { Switch } from '../../ui'
  import { short } from '../kit/format'
  import '../kit/kit.css'
  import { START } from '../types'
  import { CLOUD, CROSS, FIRST, fire, total } from './math'
  import { SWEEP, ZEROS_WANTED, type NeuronModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: NeuronModel; words: Words } = $props()

  const scene = $derived(model.scene)
  const n = (v: number) => short(v, 1)
  const sign = (v: number) => (v < 0 ? '−' : '+')
  const size = (v: number) => n(Math.abs(v))
  /** A negative input stands in brackets after the dot. */
  const factor = (v: number) => (v < 0 ? `(${n(v)})` : n(v))
  const counted = $derived(scene === 'turn' || scene === 'three' || (scene === START && model.guessed && model.play.at >= SWEEP))
  const of = $derived(total(scene === 'turn' ? CLOUD : CROSS))

  /** The step at the sum: a small picture of the bend. */
  const dot = $derived({ x: 30 + Math.max(-4, Math.min(4, model.sum)) * 6.5, y: fire(model.sum) ? 5 : 21 })
</script>

{#snippet written(w1: number, w2: number, b: number, x1: string, x2: string)}
  <b class="tone-1">{n(w1)}</b> · {x1}
  {sign(w2)} <b class="tone-1">{size(w2)}</b> · {x2}
  {sign(b)} <b class="tone-3">{size(b)}</b>
{/snippet}

<div class="tally" class:single={scene === 'three' || scene === START} class:low={scene === 'turn'}>
  <p class="main" aria-hidden="true">
    {#if scene === 'sum'}
      <span>{@render written(FIRST[0], FIRST[1], FIRST[2], factor(model.probe[0]), factor(model.probe[1]))} = <b class="tone-2">{n(model.sum)}</b></span>
    {:else if scene === 'turn'}
      <span><b class="tone-2">s</b> = {@render written(model.knobs[0], model.knobs[1], model.knobs[2], 'x₁', 'x₂')}</span>
    {:else if scene === 'bend'}
      {#if model.bent}
        <span>{words.notOne}</span>
      {:else}
        <span><b class="tone-2">s</b> = {@render written(model.one[0], model.one[1], model.one[2], 'x₁', 'x₂')}</span>
      {/if}
    {:else}
      <span class="legend">
        <i class="disc"></i>{words.wantYes}
        <i class="ring"></i>{words.wantNo}
      </span>
    {/if}
  </p>

  <div class="sub">
    {#if scene === 'sum'}
      <svg width="60" height="26" viewBox="0 0 60 26" aria-hidden="true">
        <path class="hair" d="M30 1V25" />
        <path class="step" d="M3 21H30M30 5H57" />
        <circle cx={dot.x} cy={dot.y} r="4" />
      </svg>
      <strong>{words.out(fire(model.sum))}</strong>
      <span>{words.zeros(Math.min(model.zeros.length, ZEROS_WANTED), ZEROS_WANTED)}</span>
    {:else if scene === 'bend'}
      <Switch label={words.bend} checked={model.bent} onchange={(on) => model.setBent(on)} testid="bend" />
      {#if !model.bent}<span>{words.asOne}</span>{/if}
    {:else}
      {#if scene === 'turn'}
        <span class="legend">
          <i class="disc"></i>{words.wantYes}
          <i class="ring"></i>{words.wantNo}
        </span>
      {/if}
      {#if counted}<strong>{words.right(model.right, of)}</strong>{/if}
    {/if}
  </div>
</div>

<style>
  .tally {
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: var(--space-2);
    flex: none;
    height: 104px;
    padding: var(--space-3) var(--space-6) 0;
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .main {
    min-height: 30px;
    color: var(--text-strong);
    font-size: 24px;
    line-height: 1.25;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  b {
    color: var(--tone);
    font-weight: var(--weight-semibold);
  }

  .sub {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 var(--space-4);
    min-height: var(--hit);
    font-variant-numeric: tabular-nums;
  }

  strong {
    color: var(--text-strong);
    font-weight: var(--weight-medium);
  }

  .legend {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }

  .main .legend {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  i {
    width: 12px;
    height: 12px;
    border-radius: 50%;
  }

  .disc {
    background: var(--text-strong);
  }

  .ring {
    margin-left: var(--space-3);
    border: 2px solid var(--text-strong);
  }

  svg {
    flex: none;
  }

  .hair {
    stroke: var(--line-strong);
  }

  .step {
    fill: none;
    stroke: var(--text-muted);
    stroke-width: 2;
    stroke-linecap: round;
  }

  circle {
    fill: var(--link-2);
  }

  @media (max-width: 1099px) {
    .tally {
      gap: 0;
      height: 76px;
      padding: var(--space-1) var(--page-gutter) 0;
    }

    .main {
      min-height: 24px;
      font-size: 18px;
    }
  }

  /* A phone: one line where one will do, so the plane keeps its height. */
  @media (max-width: 599px) {
    .low {
      height: 56px;
    }

    .low .sub {
      min-height: 22px;
    }

    .single {
      flex-direction: row;
      justify-content: space-between;
      align-items: center;
      height: 40px;
    }

    .single .main {
      min-height: 0;
      font-size: var(--text-small);
    }

    .single .ring {
      margin-left: var(--space-1);
    }
  }

  @media (max-width: 599px) and (max-height: 700px) {
    .tally:not(.single, .low) {
      height: 68px;
    }

    .main {
      font-size: 16px;
    }
  }
</style>

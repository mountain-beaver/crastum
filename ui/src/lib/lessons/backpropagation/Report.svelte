<script lang="ts">
  // The line of the computation above the diagram: what was just done, with its numbers. It keeps one
  // height, so the diagram under it never moves within a section.
  import { short } from '../kit/format'
  import '../kit/kit.css'
  import { START } from '../types'
  import { factor, tiny } from './format'
  import { backward, forward, BEGIN, FORK, KNOBS, LINKS, NUDGE, ORDER, X, after, type Knob, type Slot } from './math'
  import type { BackModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: BackModel; words: Words } = $props()

  const scene = $derived(model.scene)
  const n = (v: number) => short(v, 2)
  const nudged = (knob: Knob) => short(model.slopeByNudge(knob), 3)

  /** The last slope opened: what it was made of. */
  const made = $derived.by(() => {
    if (!model.opened) return null
    const slot = ORDER[model.opened - 1]
    const slopes = backward(BEGIN)
    const value = n(slopes[slot])
    const name = words.slot[slot]
    if (slot === 'y') return { name, how: `2·(${n(forward(BEGIN).y)} − 4)`, value }
    const from: Readonly<Partial<Record<Slot, Slot>>> = { w2: 'y', h: 'y', a: 'h', w1: 'a', b: 'a' }
    const incoming = slopes[from[slot]!]
    const by = slopes[slot] / incoming
    return { name, how: `${factor(incoming)}·${factor(by)}`, value }
  })
</script>

<div class="report">
  <p class="main" aria-hidden="true">
    {#if scene === 'nudge' && model.last}
      {words.nudged(words.names[model.last], short(forward({ ...BEGIN, [model.last]: BEGIN[model.last] + NUDGE }).loss, 6))}
    {:else if scene === 'back'}
      {#if made}<span>{words.slopeBy(made.name)} = {made.how} = <b class="tone-2">{made.value}</b></span>{:else}<span>{words.loss(n(model.run.loss))}</span>{/if}
    {:else if scene === 'meet'}
      <span>{words.roads(factor(model.two.dy), factor(FORK.w2), factor(model.w3))} = <b class="tone-2">{n(model.two.dh)}</b></span>
    {:else if scene === 'closed'}
      <span>a = <b class="tone-1">{n(model.w1)}</b>·{X} − 1 = {n(model.run.a)}</span>
    {:else if scene === 'vanish'}
      <span><b class="tone-3">{factor(model.rate)}</b><sup>{LINKS}</sup> = <b class="tone-2">{tiny(after(model.rate, LINKS))}</b></span>
    {:else}
      {words.loss(n(model.run.loss))}
    {/if}
  </p>

  <p class="sub" class:wrong={scene === 'back' && model.mistake}>
    {#if scene === START && model.guessed}
      {words.cost(KNOBS.length)}
    {:else if scene === 'nudge'}
      {#if model.last}<b class="tone-2">{words.slopeAbout(short(model.slopeByNudge(model.last), 1))}</b>{:else}{words.loss(n(model.run.loss))}{/if}
      <span>{words.runs(model.runs)}</span>
    {:else if scene === 'back'}
      <span role="status">
        {#if model.mistake}{words.why[model.step.slot]}{:else if model.checked}{words.compared(nudged('w1'), nudged('b'), nudged('w2'))}{/if}
      </span>
    {:else if scene === 'meet'}
      {words.loss(n(model.two.loss))}
      {#if model.two.loss === 0}<span>{words.noLoss}</span>{/if}
    {:else if scene === 'closed'}
      <span>{model.run.a > 0 ? words.openGate : words.closedGate}</span>
      <span>{words.loss(n(model.run.loss))}</span>
    {:else if scene === 'vanish'}
      {words.atStart(tiny(after(model.rate, LINKS)))}
    {/if}
  </p>
</div>

<style>
  .report {
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: var(--space-2);
    flex: none;
    height: 104px;
    padding: var(--space-3) var(--space-6) 0;
    color: var(--text-muted);
    font-size: var(--text-small);
    font-variant-numeric: tabular-nums;
  }

  .main {
    color: var(--text-strong);
    font-size: 22px;
    line-height: 1.3;
  }

  b {
    color: var(--tone);
    font-weight: var(--weight-semibold);
  }

  .sub {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-4);
    min-height: 2lh;
    line-height: 1.35;
  }

  .wrong {
    color: var(--text-strong);
  }

  sup {
    font-size: 0.6em;
  }

  @media (max-width: 1099px) {
    .report {
      gap: var(--space-1);
      height: 76px;
      padding: var(--space-1) var(--page-gutter) 0;
    }

    .main {
      font-size: 17px;
    }
  }

  @media (max-width: 599px) and (max-height: 700px) {
    .report {
      gap: 0;
      height: 62px;
    }

    .main {
      font-size: 16px;
    }

    .sub {
      font-size: var(--text-meta);
    }
  }
</style>

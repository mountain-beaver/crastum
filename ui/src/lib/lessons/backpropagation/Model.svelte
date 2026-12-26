<script lang="ts">
  import { Button } from '../../ui'
  import Dial from '../kit/Dial.svelte'
  import { short } from '../kit/format'
  import Spoken from '../kit/Spoken.svelte'
  import { START } from '../types'
  import Chain from './Chain.svelte'
  import { tiny } from './format'
  import Fork from './Fork.svelte'
  import { after, backward, KNOBS, LINKS, ORDER, type Choice } from './math'
  import { RATE, W1_MAX, W1_STEP, W3_MAX, type BackModel } from './model.svelte'
  import Net from './Net.svelte'
  import Report from './Report.svelte'
  import type { Words } from './words'

  let { model, words }: { model: BackModel; words: Words } = $props()

  const scene = $derived(model.scene)
  const n = (v: number) => short(v, 2)
  const finished = $derived(model.opened === ORDER.length)

  const label = (c: Choice) => (c.name === 'one' ? words.factor.one : `${words.factor[c.name]} = ${n(c.value)}`)
  /** Two buttons that stay in place, so the keyboard never loses them. */
  function press(i: 0 | 1) {
    if (!finished) model.choose(i)
    else if (i === 0) model.again()
    else model.compare()
  }

  const said = $derived.by(() => {
    switch (model.scene) {
      case START:
        return model.guessed && model.known === ORDER.length ? words.saidStart : ''
      case 'nudge':
        if (model.missed) return words.notStrongest
        return model.last ? words.saidNudge({ knob: words.names[model.last], slope: short(model.slopeByNudge(model.last), 1) }) : ''
      case 'back': {
        const slot = model.opened ? ORDER[model.opened - 1] : null
        return slot ? words.saidSlope({ name: words.slot[slot], value: n(backward(model.knobs)[slot]) }) : ''
      }
      case 'meet':
        return words.saidFork({ dh: n(model.two.dh), loss: n(model.two.loss) })
      case 'closed':
        return words.saidClosed({ a: n(model.run.a), loss: n(model.run.loss), w1: n(backward(model.knobs).w1) })
      case 'vanish':
        return words.saidRate({ r: n(model.rate), v: tiny(after(model.rate, LINKS)) })
    }
  })
</script>

<Report {model} {words} />
{#if scene === 'meet'}<Fork {model} {words} />{:else if scene === 'vanish'}<Chain {model} {words} />{:else}<Net {model} {words} />{/if}
<Spoken text={said} />

{#if scene !== START}
  <div class="model-controls veiled">
    {#if scene === 'nudge'}
      <div class="ask">
        <p>{model.missed ? words.notStrongest : model.all ? words.askStrongest : words.askNudge}</p>
        <div class="row">
          {#each KNOBS as k (k)}
            <Button aria-label={model.all ? words.pickButton(words.names[k]) : words.nudgeButton(words.names[k])} onclick={() => model.knob(k)}>{words.names[k]}</Button>
          {/each}
        </div>
      </div>
    {:else if scene === 'back'}
      <div class="ask">
        <p>{finished ? words.allOpen : words.askFactor(words.slot[model.step.slot])}</p>
        <div class="row">
          <Button data-testid="choice" onclick={() => press(0)}>{finished ? words.again : label(model.step.choices[0])}</Button>
          <Button data-testid="choice" aria-disabled={finished && model.checked ? 'true' : undefined} onclick={() => press(1)}>{finished ? words.compare : label(model.step.choices[1])}</Button>
        </div>
      </div>
    {:else if scene === 'meet'}
      <Dial label={words.w3} text={n(model.w3)} value={model.w3} min={-W3_MAX} max={W3_MAX} step={0.5} tone={1} oninput={(v) => model.setW3(v)} onchange={() => model.rest()} />
    {:else if scene === 'closed'}
      <Dial label={words.w1} text={n(model.w1)} value={model.w1} min={-W1_MAX} max={W1_MAX} step={W1_STEP} tone={1} oninput={(v) => model.setW1(v)} />
    {:else}
      <Dial label={words.rate} text={n(model.rate)} value={model.rate} min={RATE.min} max={RATE.max} step={RATE.step} tone={3} oninput={(v) => model.setRate(v)} onchange={() => model.rest()} />
    {/if}
  </div>
{/if}

<style>
  .ask {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
    width: 100%;
  }

  p {
    color: var(--text-muted);
    font-size: var(--text-small);
    line-height: 1.3;
  }

  .row {
    display: flex;
    gap: var(--space-2);
  }

  .row :global(button) {
    min-width: 72px;
    font-variant-numeric: tabular-nums;
  }
</style>

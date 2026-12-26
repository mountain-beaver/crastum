<script lang="ts">
  import Dial from '../kit/Dial.svelte'
  import { short } from '../kit/format'
  import Spoken from '../kit/Spoken.svelte'
  import { START } from '../types'
  import { CLOUD, CROSS, fire, total } from './math'
  import { LIMITS, SWEEP, type NeuronModel } from './model.svelte'
  import Plane from './Plane.svelte'
  import Tally from './Tally.svelte'
  import type { Words } from './words'

  let { model, words }: { model: NeuronModel; words: Words } = $props()

  const scene = $derived(model.scene)
  const n = (v: number) => short(v, 1)

  const said = $derived.by(() => {
    switch (model.scene) {
      case START:
        return model.guessed && model.play.at >= SWEEP ? words.saidStart({ right: model.right }) : ''
      case 'sum':
        return words.saidSum({ x: n(model.probe[0]), y: n(model.probe[1]), s: n(model.sum), out: fire(model.sum) })
      case 'turn':
        return words.saidTurn({ right: model.right, of: total(CLOUD) })
      case 'bend':
        return model.bent ? words.saidBent : words.saidBend({ w1: n(model.one[0]), w2: n(model.one[1]), b: n(model.one[2]) })
      case 'three':
        return words.saidThree({ a: n(model.lines[0]), b: n(model.lines[1]), right: model.right, of: total(CROSS) })
    }
  })

  interface Knob {
    label: string
    value: number
    max: number
    step: number
    tone: 1 | 3
    set: (v: number) => void
  }

  const dials = $derived.by((): Knob[] => {
    if (scene === 'turn') {
      const { w, b } = LIMITS.turn
      const labels = [words.w1, words.w2, words.bias]
      return model.knobs.map((value, i) => ({ label: labels[i], value, max: i < 2 ? w : b, step: 1, tone: i < 2 ? 1 : 3, set: (v) => model.setKnob(i as 0 | 1 | 2, v) }))
    }
    if (scene !== 'bend' && scene !== 'three') return []
    const { w, b } = LIMITS[scene]
    const labels = [words.wA, words.wB, words.bias]
    const values = scene === 'bend' ? model.mix : model.third
    const set = (i: 0 | 1 | 2, v: number) => (scene === 'bend' ? model.setMix(i, v) : model.setThird(i, v))
    return values.map((value, i) => ({ label: labels[i], value, max: i < 2 ? w : b, step: 1, tone: i < 2 ? 1 : 3, set: (v) => set(i as 0 | 1 | 2, v) }))
  })
</script>

<Tally {model} {words} />
<Plane {model} {words} />
<Spoken text={said} />

{#if dials.length}
  <div class="model-controls veiled">
    <div class="knobs">
      {#each dials as dial (dial.label)}
        <Dial label={dial.label} text={n(dial.value)} value={dial.value} min={-dial.max} max={dial.max} step={dial.step} tone={dial.tone} oninput={dial.set} onchange={() => model.rest()} />
      {/each}
    </div>
  </div>
{/if}

<style>
  /* Three in one line on every screen. */
  .knobs {
    display: grid;
    /* The bias has the longest name. */
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) minmax(0, 1.45fr);
    gap: var(--space-3);
    width: 100%;
  }
</style>

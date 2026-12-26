<script lang="ts">
  import '../kit/kit.css'
  import Dial from '../kit/Dial.svelte'
  import { short } from '../kit/format'
  import Readout from '../kit/Readout.svelte'
  import Spoken from '../kit/Spoken.svelte'
  import { START } from '../types'
  import Anti from './Anti.svelte'
  import { cube, FROM, place, walk, walked } from './math'
  import { C_MAX, N_MAX, N_MIN, type IntegralModel } from './model.svelte'
  import Race from './Race.svelte'
  import Running from './Running.svelte'
  import Strips from './Strips.svelte'
  import Walk from './Walk.svelte'
  import type { Words } from './words'

  let { model, words }: { model: IntegralModel; words: Words } = $props()
  const scene = $derived(model.scene)
  const upper = $derived(cube(model.end) + model.c)
  const lower = $derived(cube(FROM) + model.c)

  const said = $derived.by(() => {
    switch (scene) {
      case START:
        return words.saidRace(model.guessed)
      case 'strips':
        return words.saidStrips(short(model.n), short(model.sums.lower, 1), short(model.sums.upper, 1))
      case 'signed':
        return words.saidWalk(short(model.b, 1), short(place(model.b), 2), short(walked(model.b), 2))
      case 'running':
        return words.saidRunning(short(model.x, 1), short(walk(model.x), 1), short(place(model.x), 2))
      case 'anti':
        return words.saidAnti(short(model.end, 1), short(upper, 2), short(lower, 2))
    }
  })
  /** Right of the middle: the speed there is below the axis, so nothing is drawn under the number. */
  const RIGHT = '56%'
</script>

{#if scene === START}
  <Race {model} {words} />
{:else if scene === 'strips'}
  <Readout label={words.differ(short(model.sums.gap, 2))} value="{short(model.sums.lower, 1)} < s < {short(model.sums.upper, 1)}" tone={3} below />
  <Strips {model} {words} />
{:else if scene === 'signed'}
  <Readout label={words.fromStart} value={words.m(short(place(model.b), 2))} tone={3} at={RIGHT} />
  <Walk {model} {words} />
{:else if scene === 'running'}
  <Readout label={words.areaSoFar} value={words.m(short(place(model.x), 2))} tone={3} at={RIGHT} />
  <Running {model} {words} />
{:else}
  <Readout label={words.areaFrom} value="{short(upper, 2)} − {short(lower, 2)}" tone={3} />
  <Anti {model} {words} />
{/if}
<Spoken text={said} />

{#if scene === 'strips'}
  <div class="model-controls veiled">
    <Dial label={words.stripsDial} text={short(model.n)} value={model.n} min={N_MIN} max={N_MAX} step={1} tone={1} oninput={(v) => model.cut(v)} onchange={() => model.settleCut()} />
  </div>
{:else if scene === 'anti'}
  <div class="model-controls veiled">
    <Dial label={words.constant} text="+ {short(model.c)}" value={model.c} min={0} max={C_MAX} step={1} oninput={(v) => model.lift(v)} />
  </div>
{/if}

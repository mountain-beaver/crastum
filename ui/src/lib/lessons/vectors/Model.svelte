<script lang="ts">
  import Spoken from '../kit/Spoken.svelte'
  import { num, short } from '../kit/format'
  import { START } from '../types'
  import Aim from './Aim.svelte'
  import Along from './Along.svelte'
  import { CROSSING, ENGINE, WATER } from './math'
  import type { VectorModel } from './model.svelte'
  import { pair } from './pair'
  import Reach from './Reach.svelte'
  import Redraw from './Redraw.svelte'
  import River from './River.svelte'
  import type { Words } from './words'

  let { model, words }: { model: VectorModel; words: Words } = $props()

  const said = $derived.by(() => {
    switch (model.scene) {
      case START: {
        if (!model.crossed) return words.saidStill
        if (model.play.running) return ''
        const t = Math.min(model.play.at, CROSSING)
        return words.saidRiver({ t: num(t, 0), drift: num(WATER[0] * t, 0), up: num(ENGINE[1] * t, 0) })
      }
      case 'step':
        return words.saidOwn({ b: pair(model.own) })
      case 'sum':
        return words.saidSum({ a: pair(model.engine), total: pair(model.total) })
      case 'scale':
        return words.saidScale({ k: short(model.k, 1), end: pair(model.reach) })
      case 'along':
        return words.saidDot({ b: pair(model.other), n: short(model.product, 0) })
    }
  })
</script>

{#if model.scene === 'step'}
  <Redraw {model} {words} />
{:else if model.scene === 'sum'}
  <Aim {model} {words} />
{:else if model.scene === 'scale'}
  <Reach {model} {words} />
{:else if model.scene === 'along'}
  <Along {model} {words} />
{:else}
  <River {model} {words} />
{/if}
<Spoken text={said} />

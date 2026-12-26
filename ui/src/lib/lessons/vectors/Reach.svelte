<script lang="ts">
  // From the end of b some number of arrows a: the number stretches, and a minus turns round.
  import { short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import Readout from '../kit/Readout.svelte'
  import Arrow from './Arrow.svelte'
  import Grid from './Grid.svelte'
  import { BASE, FLAG, STEP } from './math'
  import { K_MAX, K_MIN, type VectorModel } from './model.svelte'
  import { add, dot, planeView, sub, times } from './plane'
  import type { Words } from './words'

  let { model, words }: { model: VectorModel; words: Words } = $props()
  const step = $derived(times(model.k, STEP))
  const ends = [add(BASE, times(K_MIN, STEP)), add(BASE, times(K_MAX, STEP))]
</script>

<Plot label={words.scaling}>
  {#snippet children(box)}
    {@const v = planeView(box, [-1.6, 9.2], [-5.6, 3.8])}
    <Grid view={v} />
    <Line d="M{v.sx(ends[0][0])} {v.sy(ends[0][1])}L{v.sx(ends[1][0])} {v.sy(ends[1][1])}" width={1.5} dashed faint />
    <Arrow view={v} step={STEP} tone={1} label="a" />
    <Arrow view={v} step={BASE} tone={2} label="b" />
    <path class="flag" aria-hidden="true" d="M{v.sx(FLAG[0])} {v.sy(FLAG[1])}v-26l18 7l-18 7" />
    <circle class="foot" aria-hidden="true" cx={v.sx(FLAG[0])} cy={v.sy(FLAG[1])} r="4" />
    <Label x={v.sx(FLAG[0]) - 20} y={v.sy(FLAG[1]) - 8} text={words.flag} tone={3} anchor="end" />
    <Arrow view={v} from={BASE} step={step} tone={1} held label={`${short(model.k, 1)} · a`} />
    <Handle
      view={v}
      x={model.reach[0]}
      y={model.reach[1]}
      label={words.tipStretch}
      value={model.k}
      min={K_MIN}
      max={K_MAX}
      text="k = {short(model.k, 1)}"
      fresh={!model.touched}
      onmove={(x, y) => model.stretch(dot(sub([x, y], BASE), STEP) / dot(STEP, STEP))}
      onnudge={(dx, dy) => model.stretch(model.k + Math.sign(dx + dy) * (Math.abs(dx + dy) > 1 ? 2 : 0.5))}
    />
  {/snippet}
</Plot>
<Readout label="k" value={short(model.k, 1)} tone={1} />

<style>
  .flag {
    fill: var(--link-3);
    stroke: var(--link-3);
    stroke-width: 2;
    stroke-linejoin: round;
  }

  .foot {
    fill: var(--link-3);
  }
</style>

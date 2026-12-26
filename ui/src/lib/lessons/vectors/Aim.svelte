<script lang="ts">
  // Engine plus current, tip to tail: the engine arrow is turned by hand, its length stays.
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import Readout from '../kit/Readout.svelte'
  import Arrow from './Arrow.svelte'
  import Grid from './Grid.svelte'
  import { POWER, WATER } from './math'
  import { AIM_MAX, type VectorModel } from './model.svelte'
  import { pair } from './pair'
  import { planeView } from './plane'
  import type { Words } from './words'

  let { model, words }: { model: VectorModel; words: Words } = $props()
  const a = $derived(model.engine)
</script>

<Plot label={words.aiming}>
  {#snippet children(box)}
    {@const v = planeView(box, [-6, 8], [-1.2, 6.2])}
    {@const r = v.sx(POWER) - v.sx(0)}
    <Grid view={v} />
    <path class="reach" aria-hidden="true" d="M{v.sx(-POWER)} {v.sy(0)}A{r} {r} 0 0 1 {v.sx(POWER)} {v.sy(0)}" />
    <path class="straight" aria-hidden="true" d="M{v.sx(0)} {v.sy(0)}V0" />
    <Label x={v.sx(0) - 8} y={v.sy(5.6)} text={words.across} anchor="end" within={box.width} quiet />

    <Arrow view={v} step={WATER} tone={2} width={2.5} faint />
    <Arrow view={v} from={WATER} step={a} tone={1} width={2.5} faint />
    <Arrow view={v} step={a} tone={1} held label={words.engine} />
    <Arrow view={v} from={a} step={WATER} tone={2} label={words.water} along={0.68} />
    <Arrow view={v} step={model.total} tone={3} width={5} label="a + b" side={-1} along={0.55} />

    <Handle
      view={v}
      x={a[0]}
      y={a[1]}
      tone={1}
      label={words.tipEngine}
      value={a[0]}
      min={-AIM_MAX}
      max={AIM_MAX}
      text={pair(a)}
      fresh={!model.touched}
      onmove={(x, y) => model.steer((POWER * x) / (Math.hypot(x, Math.max(0, y)) || 1))}
      onnudge={(dx) => model.steer(Math.round((model.aim + dx * 0.5) * 2) / 2)}
    />
  {/snippet}
</Plot>
<Readout label="a + b" value={pair(model.total)} tone={3} />

<style>
  .reach,
  .straight {
    fill: none;
    stroke: var(--line-strong);
    stroke-width: 1.5;
    stroke-dasharray: 3 6;
  }

  .straight {
    stroke: var(--text-muted);
  }
</style>

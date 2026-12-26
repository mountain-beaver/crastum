<script lang="ts">
  // A turn of the plane: every arrow is turned by the same angle.
  import Dial from '../kit/Dial.svelte'
  import { num } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Plot from '../kit/Plot.svelte'
  import Readout from '../kit/Readout.svelte'
  import Arrow from '../vectors/Arrow.svelte'
  import Grid from '../vectors/Grid.svelte'
  import { apply, planeView } from '../vectors/plane'
  import { IMAGE, rotation, towards } from './math'
  import { STEP, type EigenModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: EigenModel; words: Words } = $props()
  const LONG = 2.2
  const m = $derived(rotation(model.turn))
  const tip = $derived(towards(model.probe, LONG))
  const image = $derived(apply(m, tip))

  function nudge(by: number) {
    if (Math.abs(by) > 100) model.aim(by < 0 ? 0 : 360 - STEP)
    else model.aim(model.probe + by * STEP)
  }
</script>

<Plot label={words.turning} controls>
  {#snippet children(box)}
    {@const v = planeView(box, [-3.4, 3.4], [-2.8, 3])}
    <Grid view={v} />
    <Grid view={v} i={m.i} j={m.j} moved />
    <Arrow view={v} step={image} tone={2} label={IMAGE} side={-1} along={0.8} />
    <Arrow view={v} step={tip} tone={1} held label="v" along={0.8} />
    <Handle
      view={v}
      x={tip[0]}
      y={tip[1]}
      label={words.tipV}
      value={model.probe}
      min={0}
      max={360 - STEP}
      text={words.angle(num(model.probe, 0))}
      axis="both"
      fresh={!model.touched}
      onmove={(x, y) => model.aim((Math.atan2(y, x) * 180) / Math.PI)}
      onnudge={(dx, dy) => nudge(dx || dy)}
    />
  {/snippet}
</Plot>
<Readout label={words.turned} value={words.angle(num(model.turn > 180 ? 360 - model.turn : model.turn, 0))} tone={2} />

<div class="model-controls veiled">
  <Dial label={words.turnDial} text={words.angle(num(model.turn, 0))} value={model.turn} min={0} max={360} step={15} tone={2} oninput={(a) => model.rotate(a)} />
</div>

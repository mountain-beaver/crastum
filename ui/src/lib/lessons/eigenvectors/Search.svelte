<script lang="ts">
  // An arrow is turned until its image lies on its own line.
  import { num, short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import Readout from '../kit/Readout.svelte'
  import Arrow from '../vectors/Arrow.svelte'
  import Grid from '../vectors/Grid.svelte'
  import { planeView, times } from '../vectors/plane'
  import { IMAGE, SEARCHED, stretchOf, towards, turnBetween } from './math'
  import { STEP, type EigenModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: EigenModel; words: Words } = $props()
  const LONG = 1.3
  const tip = $derived(times(LONG, model.v))
  const image = $derived(times(LONG, model.image))
  const turned = $derived(Math.abs(turnBetween(model.v, model.image)))
  const kept = $derived(model.stretched)

  /** One step round for every arrow key; Home and End go to the first and the last angle. */
  function nudge(by: number) {
    if (Math.abs(by) > 100) model.search(by < 0 ? 0 : 360 - STEP)
    else model.search(model.angle + by * STEP)
  }
</script>

<Plot label={words.search}>
  {#snippet children(box)}
    {@const v = planeView(box, [-4.4, 4.4], [-3.4, 3.8])}
    <Grid view={v} />
    {#each model.lines as line (line)}
      {@const end = towards(line, 6)}
      {@const mark = towards(line + 180, 2.3)}
      <Line d="M{v.sx(-end[0])} {v.sy(-end[1])}L{v.sx(end[0])} {v.sy(end[1])}" tone={3} width={2} dashed />
      <Label x={v.sx(mark[0]) - 10} y={v.sy(mark[1]) + 5} text="×{short(stretchOf(SEARCHED, towards(line)) ?? 0, 1)}" tone={3} anchor="end" />
    {/each}
    <Arrow view={v} step={image} tone={2} width={kept === null ? 4 : 7} label={IMAGE} side={-1} along={0.85} />
    <Arrow view={v} step={tip} tone={1} held label="v" along={0.75} />
    <Handle
      view={v}
      x={tip[0]}
      y={tip[1]}
      label={words.tipV}
      value={model.angle}
      min={0}
      max={360 - STEP}
      text={words.angle(num(model.angle, 0))}
      axis="both"
      fresh={!model.touched}
      onmove={(x, y) => model.search((Math.atan2(y, x) * 180) / Math.PI)}
      onnudge={(dx, dy) => nudge(dx || dy)}
    />
  {/snippet}
</Plot>
<Readout label={kept === null ? words.turned : words.stretched} value={kept === null ? words.angle(num(turned, 0)) : short(kept, 1)} tone={kept === null ? 2 : 3} />

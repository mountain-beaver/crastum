<script lang="ts">
  // One arrow given, the same one to be drawn from another place: only how far and how high count.
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import Readout from '../kit/Readout.svelte'
  import { short } from '../kit/format'
  import Arrow from './Arrow.svelte'
  import Grid from './Grid.svelte'
  import { ELSEWHERE, GIVEN } from './math'
  import { OWN_X, type VectorModel } from './model.svelte'
  import { pair } from './pair'
  import { add, planeView, sub, type Vec } from './plane'
  import type { View } from '../kit/view'
  import type { Words } from './words'

  let { model, words }: { model: VectorModel; words: Words } = $props()
  const tip = $derived(add(ELSEWHERE, model.own))

  /** How far right and how far up: the two dashed legs of a step, with their numbers. */
  function legs(v: View, from: Vec, step: Vec) {
    const [x0, y0] = [v.sx(from[0]), v.sy(from[1])]
    const [x1, y1] = [v.sx(from[0] + step[0]), v.sy(from[1] + step[1])]
    return {
      d: `M${x0} ${y0}H${x1}V${y1}`,
      right: { x: (x0 + x1) / 2, y: y0 + (step[1] >= 0 ? 20 : -10), text: short(step[0], 0), shown: step[0] !== 0 },
      up: { x: x1 + (step[0] >= 0 ? 12 : -12), y: (y0 + y1) / 2 + 5, text: short(step[1], 0), shown: step[1] !== 0, anchor: step[0] >= 0 ? ('start' as const) : ('end' as const) },
    }
  }
</script>

<Plot label={words.steps}>
  {#snippet children(box)}
    {@const v = planeView(box, [-6, 5.4], [-3.6, 4.4])}
    <Grid view={v} />
    {#each [{ from: [0, 0] as Vec, step: GIVEN, tone: 1 as const }, { from: ELSEWHERE, step: model.own, tone: 2 as const }] as arrow (arrow.tone)}
      {@const l = legs(v, arrow.from, arrow.step)}
      <path class="leg tone-{arrow.tone}" aria-hidden="true" d={l.d} />
      {#if l.right.shown}<Label x={l.right.x} y={l.right.y} text={l.right.text} tone={arrow.tone} />{/if}
      {#if l.up.shown}<Label x={l.up.x} y={l.up.y} text={l.up.text} tone={arrow.tone} anchor={l.up.anchor} />{/if}
    {/each}
    <Arrow view={v} step={GIVEN} tone={1} label="a" />
    <Arrow view={v} from={ELSEWHERE} step={model.own} tone={2} held label={words.own} />
    <circle class="start" aria-hidden="true" cx={v.sx(ELSEWHERE[0])} cy={v.sy(ELSEWHERE[1])} r="5" />
    <Handle
      view={v}
      x={tip[0]}
      y={tip[1]}
      tone={2}
      label={words.tipOwn}
      value={model.own[0]}
      min={OWN_X[0]}
      max={OWN_X[1]}
      text={pair(model.own)}
      axis="both"
      fresh={!model.touched}
      onmove={(x, y) => model.draw(sub([x, y], ELSEWHERE))}
      onnudge={(dx, dy) => model.draw(add(model.own, [dx, dy]))}
    />
  {/snippet}
</Plot>
<Readout label={words.own} value={pair(model.own)} tone={2} />

<style>
  .leg {
    fill: none;
    stroke: var(--tone);
    stroke-width: 1.5;
    stroke-dasharray: 2 5;
  }

  .start {
    fill: var(--link-2);
  }
</style>

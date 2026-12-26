<script lang="ts">
  // x first columns and then y second columns, tip to tail: that is where the point (x, y) lands.
  import Dial from '../kit/Dial.svelte'
  import Label from '../kit/Label.svelte'
  import Plot from '../kit/Plot.svelte'
  import { short } from '../kit/format'
  import Arrow from '../vectors/Arrow.svelte'
  import Grid from '../vectors/Grid.svelte'
  import { pair } from '../vectors/pair'
  import { planeView, times, type Vec } from '../vectors/plane'
  import { FLAG, PUZZLE } from './math'
  import Matrix from './Matrix.svelte'
  import { COUNT, type MatrixModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: MatrixModel; words: Words } = $props()

  /** One arrow for each column taken, turned round when the count is negative. */
  const stairs = $derived.by(() => {
    const out: { from: Vec; step: Vec; tone: 1 | 2 }[] = []
    let from: Vec = [0, 0]
    const walk = (count: number, column: Vec, tone: 1 | 2) => {
      for (let n = 0; n < Math.abs(count); n++) {
        const step = times(Math.sign(count), column)
        out.push({ from, step, tone })
        from = [from[0] + step[0], from[1] + step[1]]
      }
    }
    walk(model.across, PUZZLE.i, 1)
    walk(model.up, PUZZLE.j, 2)
    return out
  })
</script>

<Plot label={words.mixing} controls>
  {#snippet children(box)}
    {@const v = planeView(box, [-6.4, 6.4], [-4.2, 5])}
    {@const end = model.mixed}
    {@const above = model.across > 0 && model.up >= 0}
    <Grid view={v} i={PUZZLE.i} j={PUZZLE.j} />
    <path class="flag" aria-hidden="true" d="M{v.sx(FLAG[0])} {v.sy(FLAG[1])}v-24l16 6l-16 6" />
    <Label x={v.sx(FLAG[0]) - 4} y={v.sy(FLAG[1]) - 36} text={words.flag} tone={3} anchor="start" within={box.width} />
    {#each stairs as s, n (n)}
      <Arrow view={v} from={s.from} step={s.step} tone={s.tone} width={3.5} />
    {/each}
    <circle class="end" aria-hidden="true" cx={v.sx(end[0])} cy={v.sy(end[1])} r="7" />
    <!-- Up and to the right the flag is near: there the number stands on the other side of the arrows. -->
    <Label x={v.sx(end[0]) + (above ? -14 : 14)} y={v.sy(end[1]) + (above ? -14 : 20)} text={pair(end)} tone={3} anchor={above ? 'end' : 'start'} within={box.width} />
  {/snippet}
</Plot>
<Matrix m={PUZZLE} label={words.move} />

<div class="model-controls veiled">
  <Dial label={words.countAcross} text={short(model.across, 0)} value={model.across} min={-COUNT} max={COUNT} step={1} tone={1} oninput={(x) => model.mix(x, model.up)} />
  <Dial label={words.countUp} text={short(model.up, 0)} value={model.up} min={-COUNT} max={COUNT} step={1} tone={2} oninput={(y) => model.mix(model.across, y)} />
</div>

<style>
  .flag {
    fill: var(--link-3);
    stroke: var(--link-3);
    stroke-width: 2;
    stroke-linejoin: round;
  }

  .end {
    fill: var(--link-3);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }
</style>

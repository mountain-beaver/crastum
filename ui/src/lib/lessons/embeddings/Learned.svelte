<script lang="ts">
  // The learned map: no axes with names, only places. The step from cat to kitten is carried to
  // another word, and the nearest word to its end is read off.
  import { short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Plot from '../kit/Plot.svelte'
  import Arrow from '../vectors/Arrow.svelte'
  import { sub } from '../vectors/plane'
  import { frame } from './frame'
  import { distance, HIGH, PLACES, STEP, WIDE, type Place } from './math'
  import type { MapModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words, extra }: { model: MapModel; words: Words; extra: number } = $props()

  const NAMES = Object.keys(PLACES) as Place[]
  /** Names that go under their point, out of the way of the arrows. */
  const BELOW: ReadonlySet<Place> = new Set(['cat', 'dog', 'puppy', 'horse'])

  /**
   * Where a name is written. The sheep's stands left of its point, for below it the kitten's name is
   * in the way; a name whose point lies under the handle steps further off.
   */
  function spot(name: Place, x: number, y: number, wide: boolean) {
    const under = distance(model.point, PLACES[name]) < 0.6
    if (name === 'sheep') return { x: x - (under ? 30 : 12), y: y + 5, 'text-anchor': 'end' }
    const off = BELOW.has(name) ? (under ? 40 : wide ? 24 : 19) : under ? -32 : wide ? -24 : -18
    return { x, y: y + off, 'text-anchor': 'middle' }
  }
  const found = $derived(model.touched ? words.closest(words.places[model.closest]) : '')
  const at = $derived(`${short(model.point[0], 2)}, ${short(model.point[1], 2)}`)
</script>

<Plot label={words.learned} controls>
  {#snippet children(box)}
    {@const f = frame(box, extra, false)}
    {@const v = f.view}
    <g class:wide={f.wide} aria-hidden="true">
      <Arrow view={v} from={PLACES.cat} step={STEP} tone={3} width={3} />
      <Arrow view={v} from={PLACES[model.from]} step={sub(model.point, PLACES[model.from])} tone={3} width={3} dashed held />
      {#each NAMES as name (name)}
        {@const p = PLACES[name]}
        <circle class:near={model.touched && name === model.closest} cx={v.sx(p[0])} cy={v.sy(p[1])} r={f.wide ? 7 : 5} />
        <text class:near={model.touched && name === model.closest} {...spot(name, v.sx(p[0]), v.sy(p[1]), f.wide)}>{words.places[name]}</text>
      {/each}
      <text class="top tone-3" x={f.wide ? 40 : 14} y={f.wide ? 46 : 24}>{words.step}</text>
      <text class="top" x={f.wide ? 40 : 14} y={f.wide ? 76 : 42}>{found}</text>
    </g>
    <Handle
      view={v}
      x={model.point[0]}
      y={model.point[1]}
      tone={3}
      axis="both"
      label={words.end}
      value={model.point[0]}
      min={0}
      max={WIDE}
      text={found ? `${at}. ${found}` : at}
      fresh={!model.touched && model.point[1] < HIGH}
      onmove={(x, y) => model.move([x, y])}
      onnudge={(dx, dy) => model.nudge(dx, dy)}
    />
  {/snippet}
</Plot>

<style>
  text {
    fill: var(--text-strong);
    stroke: var(--surface-sunken);
    stroke-width: 4;
    stroke-linejoin: round;
    paint-order: stroke;
    font-size: 13px;
    font-weight: var(--weight-medium);
  }

  circle {
    fill: var(--link-1);
  }

  circle.near {
    stroke: var(--text-strong);
    stroke-width: 2.5;
  }

  text.near {
    text-decoration: underline;
  }

  .top {
    fill: var(--tone, var(--text-strong));
    font-size: 15px;
  }

  .wide text {
    font-size: 19px;
  }

  .wide .top {
    font-size: 22px;
  }
</style>

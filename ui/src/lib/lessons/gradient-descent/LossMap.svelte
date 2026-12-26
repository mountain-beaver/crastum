<script lang="ts">
  // Two knobs seen from above: rings of equal loss, the gradient, and the path against it.
  import { short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import { MAP_X, MAP_Y, STEEP } from './math'
  import type { DescentModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: DescentModel; words: Words } = $props()

  /** Loss of each ring; closer together where the ground is steeper. */
  const LEVELS = [92, 72, 55, 41, 29, 20, 13.5, 9.2, 5.9, 3.4, 1.7, 0.6, 0.1]
  const viewOf = (box: Box) => new View(MAP_X, MAP_Y, box, true)

  const visited = $derived(model.trail.slice(0, model.step + 1))
  const steps = $derived(model.trail.length > 1 ? [...visited, model.spot] : [])

  /** An arrow of the gradient, in pixels: longer where it is steeper, never out of proportion. */
  function uphill(v: View) {
    const [ga, gb] = model.gradient
    const size = Math.hypot(ga, gb)
    const length = Math.min(96, v.box.height * 0.2, 26 + 8 * size)
    const [x, y] = [v.sx(model.spot[0]), v.sy(model.spot[1])]
    return { size, x: x + (ga / size) * length, y: y - (gb / size) * length }
  }
</script>

<Plot label={words.map} controls>
  {#snippet children(box)}
    {@const v = viewOf(box)}
    {@const unit = v.sx(1) - v.sx(0)}
    {@const px = v.sx(model.spot[0])}
    {@const py = v.sy(model.spot[1])}
    {@const up = uphill(v)}
    <g aria-hidden="true">
      {#each LEVELS as level (level)}
        <ellipse class="ring" cx={v.sx(0)} cy={v.sy(0)} rx={Math.sqrt(2 * level) * unit} ry={Math.sqrt((2 * level) / STEEP) * unit} />
      {/each}
      <path class="axis" d="M0 {v.sy(0)}H{box.width}M{v.sx(0)} 0V4000" />
    </g>
    <Label x={box.width - 14} y={v.sy(0) - 10} text="a" anchor="end" quiet />
    <Label x={v.sx(0) + 12} y={20} text="b" anchor="start" quiet />

    {#if steps.length > 1}
      <Line d={steps.map(([a, b], i) => `${i ? 'L' : 'M'}${v.sx(a)} ${v.sy(b)}`).join('')} tone={3} width={2.5} />
      {#each visited as [a, b], i (i)}<circle class="was" cx={v.sx(a)} cy={v.sy(b)} r="3.5" />{/each}
    {:else if up.size > 0.05}
      <Line d="M{px} {py}L{up.x} {up.y}" tone={2} width={4} arrow />
      <Label x={up.x + 14} y={Math.max(20, Math.min(box.height - 12, up.y + (up.y < py ? 4 : 10)))} text={words.gradient} tone={2} anchor="start" within={box.width} />
      <Line d="M{px} {py}L{v.sx(model.spot[0] - model.eta * model.gradient[0])} {v.sy(model.spot[1] - model.eta * model.gradient[1])}" tone={3} width={4} arrow />
    {/if}

    <Handle
      view={v}
      x={model.spot[0]}
      y={model.spot[1]}
      label={words.start}
      value={model.a}
      min={MAP_X[0]}
      max={MAP_X[1]}
      text={words.spotAt(short(model.spot[0], 1), short(model.spot[1], 1))}
      axis="both"
      fresh={!model.touched}
      onmove={(a, b) => model.dragMap(a, b)}
      onnudge={(da, db) => model.nudgeMap(da, Math.abs(da) > 100 ? 0 : db)}
      onrelease={() => model.run()}
    />
  {/snippet}
</Plot>

<style>
  .ring {
    fill: var(--text-strong);
    fill-opacity: 0.028;
    stroke: var(--line-strong);
    stroke-width: 1.25;
  }

  .axis {
    fill: none;
    stroke: var(--line-strong);
    stroke-dasharray: 2 6;
  }

  .was {
    fill: var(--link-1);
  }
</style>

<script lang="ts">
  // A curve above and its slope below, drawn while the point moves.
  import Axes from '../kit/Axes.svelte'
  import { num, short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import { WAVE, WAVE_SLOPE_Y, waveSlope } from './math'
  import { X_MAX, type SlopeModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: SlopeModel; words: Words } = $props()
  const y = $derived(WAVE.f(model.x))

  function views(box: Box) {
    const upper = Math.round(box.height * 0.54)
    return {
      top: new View(model.graph.x, model.graph.y, { ...box, height: upper }),
      low: new View(WAVE.x, WAVE_SLOPE_Y, { ...box, top: box.top + upper + 10, height: box.height - upper - 10 }),
    }
  }

  function tangent(v: View) {
    const kx = v.box.width / (v.x[1] - v.x[0])
    const ky = v.box.height / (v.y[1] - v.y[0])
    const dx = 84 / Math.hypot(kx, model.slope * ky)
    const at = (d: number) => `${v.sx(model.x + d)} ${v.sy(y + model.slope * d)}`
    return `M${at(-dx)}L${at(dx)}`
  }
</script>

<Plot label={words.wave}>
  {#snippet children(box)}
    {@const { top, low } = views(box)}
    {@const px = top.sx(model.x)}
    <Axes view={top} numbers="none" grid={false} />
    <Line d={top.path(model.graph.f)} width={3.5} />
    <Label x={box.width - 14} y={22} text={words.height} anchor="end" quiet />

    <path class="split" d="M0 {low.box.top - 5}H{box.width}" />
    <Axes view={low} x="x" numbers="x" grid={false} every={70} />
    <Label x={box.width - 14} y={low.box.top + 20} text={words.slopeCurve} tone={3} anchor="end" />
    <Line d={low.path(waveSlope, model.drawn)} tone={3} width={3.5} />

    <Line d="M{px} {top.sy(y)}V{low.sy(model.slope)}" width={1.5} dashed faint />
    <Line d={tangent(top)} tone={3} width={3.5} />
    <Line d="M{px} {low.sy(0)}V{low.sy(model.slope)}" tone={3} width={2} faint />
    <circle class="pen" cx={px} cy={low.sy(model.slope)} r="6" />
    <Handle
      view={top}
      x={model.x}
      {y}
      tone="ink"
      label={words.point}
      value={model.x}
      min={-X_MAX}
      max={X_MAX}
      text={words.saidTrace(short(model.x, 2), num(model.slope, 2))}
      fresh={!model.touched}
      onmove={(x) => model.trace(x)}
      onnudge={(dx, dy) => model.trace(Math.round((model.x + (dx || dy) * 0.1) * 10) / 10)}
    />
  {/snippet}
</Plot>

<style>
  .split {
    fill: none;
    stroke: var(--line);
  }

  .pen {
    fill: var(--link-3);
  }
</style>

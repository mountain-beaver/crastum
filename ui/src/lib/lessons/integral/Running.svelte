<script lang="ts">
  // The speed above; below, the area up to each moment as a curve of its own, with its tangent.
  import Axes from '../kit/Axes.svelte'
  import { short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import { place, SPAN, walk } from './math'
  import type { IntegralModel } from './model.svelte'
  import Signed from './Signed.svelte'
  import type { Words } from './words'

  let { model, words }: { model: IntegralModel; words: Words } = $props()
  const t = $derived(model.x)

  function views(box: Box) {
    const upper = Math.round(box.height * 0.5)
    return {
      top: new View([0, 6.5], [-8.8, 6.6], { ...box, top: 2, height: upper }),
      low: new View([0, 6.5], [-13, 7], { ...box, top: upper + 12, height: box.height - upper - 16 }),
    }
  }

  function tangent(v: View) {
    const kx = v.box.width / (6.5 - 0)
    const ky = v.box.height / 20
    const d = 56 / Math.hypot(kx, walk(t) * ky)
    const at = (by: number) => `${v.sx(t + by)} ${v.sy(place(t) + walk(t) * by)}`
    return `M${at(-d)}L${at(d)}`
  }
</script>

<Plot label={words.running}>
  {#snippet children(box)}
    {@const { top, low } = views(box)}
    {@const px = top.sx(t)}
    <Axes view={top} numbers="none" grid={false} />
    <Signed view={top} to={t} />
    <!-- The speed line falls to the right: the words go above it on the right, under it on the left. -->
    <Label x={px + (t > 4.8 ? -10 : 10)} y={top.sy(walk(t)) + (t > 4.8 ? 18 : -9)} text="v = {short(walk(t), 1)}" tone={2} anchor={t > 4.8 ? 'end' : 'start'} within={box.width} />

    <path class="split" d="M0 {low.box.top - 6}H{box.width}" />
    <Axes view={low} x={words.time} numbers="x" grid={false} />
    <Label x={box.width - 12} y={low.box.top + 16} text="A(t)" tone={3} anchor="end" />
    <Line d={low.path(place, [0, model.reached])} tone={3} width={3.5} />
    <Line d="M{px} {top.sy(0)}V{low.sy(place(t))}" width={1.5} dashed faint />
    <Line d={tangent(low)} width={2.5} />
    <circle class="pen" cx={px} cy={low.sy(place(t))} r="6" />

    <Handle
      view={top}
      x={t}
      y={0}
      tone={1}
      label={words.rightEdge}
      value={t}
      min={0}
      max={SPAN}
      text={words.saidRunning(short(t, 1), short(walk(t), 1), short(place(t), 2))}
      fresh={!model.touched}
      onmove={(to) => model.run(to)}
      onnudge={(dx, dy) => {
        model.run(model.x + (dx || dy) * 0.1)
        model.settleRun()
      }}
      onrelease={() => model.settleRun()}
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

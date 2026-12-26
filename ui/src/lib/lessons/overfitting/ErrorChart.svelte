<script lang="ts">
  // Two curves of error over the degree, drawn as far as the learner has been.
  import Axes from '../kit/Axes.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import Points from '../linear-regression/Points.svelte'
  import type { Point } from '../linear-regression/math'
  import { DEGREES, KNOWN, missOf, NEW, BASE } from './math'
  import type { CurveModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: CurveModel; words: Words } = $props()

  const curveOf = (test: readonly Point[]) => DEGREES.map((d): Point => [d, missOf(d, test)])
  const known = curveOf(KNOWN.slice(0, BASE))
  const fresh = curveOf(NEW)

  const viewOf = (box: Box) => new View([0.4, 9.6], [-0.4, 3.8], box)
  const joined = (v: View, points: readonly Point[]) => points.map(([x, y], i) => `${i ? 'L' : 'M'}${v.sx(x)} ${v.sy(y)}`).join('')
</script>

<Plot label={words.chart} controls>
  {#snippet children(box)}
    {@const v = viewOf(box)}
    <!-- One line for every whole degree; the slider under the chart names the axis. -->
    <Axes view={v} y={words.missAxis} every={box.width / 11} everyY={box.height / 5} />
    <!-- Up to the higher of the two points: further it would run through the numbers above. -->
    <Line d="M{v.sx(model.degree)} {v.sy(0)}V{v.sy(Math.max(known[model.degree - 1][1], fresh[model.degree - 1][1]))}" tone={2} width={2} dashed />
    {#each [[known, 1], [fresh, 3]] as const as [points, tone] (tone)}
      {@const seen = points.slice(0, model.reached)}
      <Line d={joined(v, seen)} {tone} width={3} />
      <Points view={v} points={seen} {tone} r={4} />
      <Points view={v} points={[points[model.degree - 1]]} {tone} r={8} />
    {/each}
  {/snippet}
</Plot>

<script lang="ts">
  // The loss of every prediction: the curve appears where the learner has walked.
  import Axes from '../kit/Axes.svelte'
  import { short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import Points from '../linear-regression/Points.svelte'
  import { ANSWERS, mean, squared } from './math'
  import { KNOB_AT, KNOB_MAX, P_MIN, type LossModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: LossModel; words: Words } = $props()

  const loss = (p: number) => squared(ANSWERS, p)
  const viewOf = (box: Box) => new View([3, 28], [-60, 720], box)
</script>

<Plot label={words.curve}>
  {#snippet children(box)}
    {@const v = viewOf(box)}
    {@const x = v.sx(model.p)}
    {@const y = v.sy(model.squares)}
    {@const floor = v.sy(0)}
    <Axes view={v} x={words.minutes} y={words.lossAxis} everyY={90} />
    <Line d="M{v.sx(KNOB_AT)} {v.sy(loss(KNOB_AT))}H{box.width}" width={1.5} dashed faint />
    <!-- Inside the bowl: the curve is far below the middle of this level. -->
    <Label x={v.sx(mean(ANSWERS))} y={v.sy(loss(KNOB_AT)) - 8} text={words.level(short(loss(KNOB_AT), 0))} quiet />
    <Line d={v.path(loss, model.seen)} tone={2} width={3.5} />
    <Line d="M{x} {y}V{floor}" tone={1} width={2} dashed />
    <Points view={v} points={ANSWERS.map((a) => [a, 0] as const)} r={4} />
    <circle class="start" cx={v.sx(KNOB_AT)} cy={v.sy(loss(KNOB_AT))} r="5" />
    <Label {x} y={floor - 12} text={words.predictionAt(short(model.p, 0))} tone={1} within={box.width} />
    <Handle
      view={v}
      x={model.p}
      y={model.squares}
      label={words.prediction}
      value={model.p}
      min={P_MIN}
      max={KNOB_MAX}
      text="{words.predictionAt(short(model.p, 0))}, {words.level(short(model.squares, 0))}"
      fresh={!model.touched}
      onmove={(at) => model.move(at)}
      onnudge={(dx, dy) => model.nudge(dx || dy)}
      onrelease={() => model.rest()}
    />
  {/snippet}
</Plot>

<style>
  .start {
    fill: var(--link-2);
  }
</style>

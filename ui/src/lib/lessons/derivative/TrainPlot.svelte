<script lang="ts">
  // The curve of the train: a line turned by feel, the second point and its triangle, the magnifier.
  import Axes from '../kit/Axes.svelte'
  import { num, short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import { START } from '../types'
  import { AT, TRAIN, zoomed } from './math'
  import { H_MAX, H_MIN, LEAN_MAX, type SlopeModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: SlopeModel; words: Words } = $props()

  const guessing = $derived(model.scene === START)
  const ay = TRAIN.f(AT)
  const y = $derived(TRAIN.f(AT + model.h))

  function viewOf(box: Box): View {
    const window = model.times > 1.001 ? zoomed(TRAIN, AT, model.times) : { x: model.graph.x, y: model.graph.y }
    return new View(window.x, window.y, box)
  }

  /** A line through the point at second 2, from edge to edge. */
  const through = (v: View, slope: number) => {
    const at = (x: number) => `${v.sx(x)} ${v.sy(ay + slope * (x - AT))}`
    return `M${at(v.x[0])}L${at(v.x[1])}`
  }

  /** Where the hand of the turned line is: always the same distance from the point. */
  function hand(v: View, slope: number) {
    const kx = v.box.width / (v.x[1] - v.x[0])
    const ky = v.box.height / (v.y[1] - v.y[0])
    const length = Math.min(170, v.box.width * 0.36, v.box.height * 0.42)
    const dx = length / Math.hypot(kx, slope * ky)
    return { x: AT + dx, y: ay + slope * dx }
  }
</script>

<Plot label={words.train} controls>
  {#snippet children(box)}
    {@const v = viewOf(box)}
    {@const [px, py] = [v.sx(AT), v.sy(ay)]}
    <Axes view={v} x={words.seconds} y={words.metres} numbers={model.times > 1.5 ? 'x' : 'both'} everyY={110} floor={model.times > 1.5 ? v.y[0] + (v.y[1] - v.y[0]) * 0.07 : 0} />
    <Line d={v.path(model.graph.f, [0, v.x[1]])} width={3.5} />

    {#if guessing}
      {#if model.guessed !== null}
        <Line d={through(v, model.guessed)} tone={3} width={2} dashed faint />
        {#if Math.abs(model.guessed - 4) > 0.35}
          {@const g = hand(v, model.guessed)}
          {@const under = model.guessed < 4}
          <Label x={v.sx(g.x)} y={v.sy(g.y) + (under ? 30 : -14)} text={words.yourGuess} anchor={under ? 'start' : 'end'} within={box.width} quiet />
        {/if}
      {/if}
      <Line d={through(v, model.lean.value)} tone={3} />
      <circle class="fixed" cx={px} cy={py} r="7" />
      {@const at = hand(v, model.lean.value)}
      <Handle
        view={v}
        x={at.x}
        y={at.y}
        tone={3}
        label={words.yourLine}
        value={model.lean.value}
        min={0}
        max={LEAN_MAX}
        text="{num(model.lean.value, 1)} {words.perSecond}"
        axis="y"
        fresh={!model.touched && model.guessed === null}
        disabled={model.guessed !== null}
        onmove={(x, yy) => model.aim(x, yy)}
        onnudge={(dx, dy) => model.turn(Math.round((model.lean.value + (dx || dy) * 0.1) * 10) / 10)}
      />
    {:else if model.scene === 'zoom'}
      <Line d={through(v, 4)} tone={3} width={2.5} />
      <circle class="fixed" cx={px} cy={py} r="7" />
      <Label x={v.sx(v.x[0] + (v.x[1] - v.x[0]) * 0.8) + 18} y={v.sy(ay + 4 * (v.x[0] + (v.x[1] - v.x[0]) * 0.8 - AT)) + 30} text={words.tangent} tone={3} anchor="start" within={box.width} />
    {:else}
      {@const bx = v.sx(AT + model.h)}
      {@const by = v.sy(y)}
      <Line d={through(v, model.slope)} tone={3} />
      <Line d="M{px} {py}H{bx}" tone={1} width={4} />
      <Line d="M{bx} {py}V{by}" tone={2} width={4} />
      {#if bx - px > 6}
        <Label x={(px + bx) / 2} y={py + 26} text="h = {short(model.h, 2)} {words.s}" tone={1} within={box.width} />
        {#if py - by > 40}
          {@const inside = box.width - bx < 84}
          <Label x={bx + (inside ? -14 : 14)} y={inside ? py - (py - by) * 0.28 : (py + by) / 2 + 5} text="{short(y - ay, 2)} {words.m}" tone={2} anchor={inside ? 'end' : 'start'} />
        {/if}
      {/if}
      <circle class="fixed" cx={px} cy={py} r="7" />
      <Handle
        view={v}
        x={AT + model.h}
        {y}
        tone="ink"
        label={words.secondPoint}
        value={model.h}
        min={H_MIN}
        max={H_MAX}
        text="h = {short(model.h, 2)} {words.s}"
        fresh={!model.touched}
        onmove={(x) => model.bring(x - AT)}
        onnudge={(dx, dy) => model.nudge(dx || dy)}
      />
    {/if}
  {/snippet}
</Plot>

<style>
  .fixed {
    fill: var(--text-strong);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }
</style>

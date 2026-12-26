<script lang="ts">
  // Five answers on a line and what a prediction costs: squares or lengths of the misses, or, when
  // one answer is dragged away, only the two best predictions.
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { short } from '../kit/format'
  import { ticks, View, type Box } from '../kit/view'
  import Points from '../linear-regression/Points.svelte'
  import { START } from '../types'
  import { absolute, labelled, sides, squared, WILD } from './math'
  import { FAR_MAX, FAR_MIN, NEAR_END, P_MAX, P_MIN, RIVALS, type LossModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: LossModel; words: Words } = $props()

  const FROM = 4
  /** The longest miss any prediction can make among the near answers. */
  const LONGEST = 21
  const scene = $derived(model.scene)
  const wild = $derived(scene === 'wild')

  /** One unit is as long across as down, so that squares are squares. */
  function viewOf(box: Box): View {
    const high = Math.max(118, Math.min(170, box.height * 0.22))
    // Nothing hangs far below the line at the start and with the runaway answer: it sits lower.
    const axis = scene === START ? box.height * 0.4 : wild ? Math.max(120, box.height * 0.3) : high
    const end = model.end.value
    const room = box.height - axis - 10
    const unit = Math.min(box.width / (end - FROM), end > NEAR_END ? Infinity : room / LONGEST)
    const middle = (FROM + end) / 2
    const half = box.width / unit / 2
    return new View([middle - half, middle + half], [-(box.height - axis) / unit, axis / unit], box)
  }
</script>

<Plot label={words.line}>
  {#snippet children(box)}
    {@const v = viewOf(box)}
    {@const axis = v.sy(0)}
    {@const px = v.sx(model.p)}
    {@const unit = v.sx(1) - v.sx(0)}
    <!-- A number of the axis under one of these marks would be crossed by it. -->
    {@const crossed = scene === 'square' || scene === 'length' ? [px] : wild ? [v.sx(model.mean), v.sx(model.median), v.sx(model.far)] : []}

    {#if scene === 'square'}
      {#each model.answers as a, i (i)}
        {@const side = Math.abs(v.sx(a) - px)}
        <rect class="square" x={Math.min(px, v.sx(a))} y={axis} width={side} height={side} />
      {/each}
    {/if}

    <g aria-hidden="true">
      <path class="axis" d="M0 {axis}H{box.width}" />
      <path class="axis" d={ticks([FROM, model.end.value], (model.end.value - FROM) / 1).map((t) => `M${v.sx(t)} ${axis - 3}v6`).join('')} />
      {#each ticks([FROM + 1, model.end.value], box.width / 56).filter((t) => v.sx(t) < box.width - (wild ? 72 : 12) && !crossed.some((at) => Math.abs(at - v.sx(t)) < 12)) as t (t)}
        <text class="tick" x={v.sx(t)} y={axis + 20}>{short(t, 0)}</text>
      {/each}
      <!-- The two sides of the misses take this line once a goal is met. -->
      {#if wild}
        <text class="tick name end-of-line" x={box.width - 8} y={axis + 20}>{words.minutes}</text>
      {:else if scene === START || (!model.done && px > 70)}
        <text class="tick name" x="8" y={axis - 12}>{words.minutes}</text>
      {/if}
    </g>

    {#if scene === 'square'}
      {#each labelled(model.answers, model.p, unit) as a (a)}
        <Label x={v.sx(a) + (a < model.p ? 6 : -6)} y={axis + Math.abs(v.sx(a) - px) - 7} text={short((a - model.p) ** 2, 0)} tone={2} anchor={a < model.p ? 'start' : 'end'} />
      {/each}
    {:else if scene === 'length'}
      {@const row = Math.min(104, (box.height - axis - 40) / model.answers.length)}
      {#each model.answers as a, i (i)}
        {@const y = axis + 36 + row * (i + 0.4)}
        <Line d="M{v.sx(a)} {axis}V{y}" width={1} dashed faint />
        <Line d="M{px} {y}H{v.sx(a)}" tone={3} width={6} />
        <circle class="end" cx={v.sx(a)} cy={y} r="4" />
        <Label x={v.sx(a) + (a < model.p ? -10 : 10)} y={y + 5} text={short(Math.abs(a - model.p), 0)} tone={3} anchor={a < model.p ? 'end' : 'start'} within={box.width} />
      {/each}
    {/if}

    {#if scene === 'square' || scene === 'length'}
      <Line d="M{px} {axis - 40}V{box.height}" tone={1} width={2.5} />
      <!-- Beside the handle, on the side with more room: the readout holds the top. -->
      {@const low = px > box.width / 2}
      <Label x={px + (low ? -32 : 32)} y={axis - 39} text={words.predictionAt(short(model.p, 0))} tone={1} anchor={low ? 'end' : 'start'} />
      {#if model.done}
        {@const s = sides(model.answers, model.p)}
        <Label x={px - 14} y={axis - 12} text={scene === 'square' ? words.left(short(s.left, 0)) : words.countLeft(s.fewer)} anchor="end" within={box.width} quiet />
        <Label x={px + 14} y={axis - 12} text={scene === 'square' ? words.right(short(s.right, 0)) : words.countRight(s.more)} anchor="start" within={box.width} quiet />
      {/if}
    {/if}

    {#if scene === START}
      {#each RIVALS as p, i (p)}
        <Line d="M{v.sx(p)} {axis - 34}V{axis}" tone={1} width={3} />
        <Label x={v.sx(p) + (i ? 2 : -2)} y={axis - 44} text={short(p, 0)} tone={1} anchor={i ? 'start' : 'end'} />
      {/each}
      <Label x={v.sx((RIVALS[0] + RIVALS[1]) / 2)} y={axis - 72} text={words.guessed} tone={1} within={box.width} />
      {#if model.guessed}
        {@const wide = box.width >= 500}
        {@const [c0, c1, c2] = wide ? [box.width * 0.24, box.width * 0.54, box.width * 0.8] : [74, box.width * 0.55, box.width * 0.82]}
        {@const top = axis + (wide ? 110 : 62)}
        <g class="score" class:wide aria-hidden="true">
          <text class="tone-3" x={c1} y={top}>{words.byLengths}</text>
          <text class="tone-2" x={c2} y={top}>{words.bySquares}</text>
        {#each RIVALS as p, i (p)}
          {@const y = top + (wide ? 58 : 32) * (i + 1)}
          {@const other = RIVALS[1 - i]}
          <text class="tone-ink name-of" x={c0} {y}>{words.predictionAt(short(p, 0))}</text>
          <text class="tone-3" class:loses={absolute(model.answers, p) > absolute(model.answers, other)} x={c1} {y}>{short(absolute(model.answers, p), 0)}</text>
          <text class="tone-2" class:loses={squared(model.answers, p) > squared(model.answers, other)} x={c2} {y}>{short(squared(model.answers, p), 0)}</text>
        {/each}
        </g>
      {/if}
    {/if}

    {#if wild}
      {@const mx = v.sx(model.mean)}
      {@const dx = v.sx(model.median)}
      {@const fx = v.sx(model.far)}
      <!-- What the far answer costs each prediction: a square that runs, a length that only grows. -->
      <rect class="square" x={Math.min(mx, fx)} y={axis} width={Math.abs(fx - mx)} height={Math.abs(fx - mx)} />
      {#if Math.abs(fx - mx) >= 44}
        <Label x={fx - 6} y={axis + Math.abs(fx - mx) - 7} text={short((model.far - model.mean) ** 2, 0)} tone={2} anchor="end" />
      {/if}
      <Line d="M{dx} {axis - 26}H{fx}" tone={3} width={6} />
      {#if fx - dx >= 120}<Label x={(dx + fx) / 2} y={axis - 36} text={short(model.far - model.median, 0)} tone={3} />{/if}
      <Line d="M{mx} {axis - 12}V{axis + 12}" tone={2} width={4} />
      <Line d="M{dx} {axis - 34}V{axis + 12}" tone={3} width={4} />
      <Points view={v} points={model.answers.filter((_, i) => i !== WILD).map((a) => [a, 0] as const)} r={6} />
      <Label x={v.sx(model.far)} y={axis - 46} text={words.farAt(short(model.far, 0))} within={box.width} />
      <circle class="grip" cx={v.sx(model.far)} cy={axis} r="15" />
      <Handle
        view={v}
        x={model.far}
        y={0}
        tone="ink"
        label={words.farName}
        value={model.far}
        min={FAR_MIN}
        max={FAR_MAX}
        text={words.farAt(short(model.far, 0))}
        fresh={!model.touched}
        onmove={(x) => model.moveFar(x)}
        onnudge={(dx, dy) => model.moveFar(model.far + (dx || dy))}
      />
    {:else}
      <Points view={v} points={model.answers.map((a) => [a, 0] as const)} r={Math.max(4, Math.min(7, unit * 0.42))} />
    {/if}

    {#if scene === 'square' || scene === 'length'}
      <Handle
        view={v}
        x={model.p}
        y={44 / unit}
        label={words.prediction}
        value={model.p}
        min={P_MIN}
        max={P_MAX}
        text={words.predictionAt(short(model.p, 0))}
        fresh={!model.touched}
        onmove={(x) => model.move(x)}
        onnudge={(dx, dy) => model.nudge(dx || dy)}
        onrelease={() => model.rest()}
      />
    {/if}
  {/snippet}
</Plot>

<style>
  .square {
    fill: var(--link-2);
    fill-opacity: 0.13;
    stroke: var(--link-2);
    stroke-width: 1.5;
  }

  .axis {
    fill: none;
    stroke: var(--line-strong);
    stroke-width: 1.5;
  }

  .tick {
    fill: var(--text-muted);
    stroke: var(--surface-sunken);
    stroke-width: 4;
    paint-order: stroke;
    font-size: 12px;
    text-anchor: middle;
    font-variant-numeric: tabular-nums;
  }

  .name {
    text-anchor: start;
    font-size: 13px;
  }

  /* The score of the two predictions: as large as the room under the line allows. */
  .score text {
    fill: var(--tone);
    font-size: 14px;
    font-weight: var(--weight-medium);
    text-anchor: middle;
    font-variant-numeric: tabular-nums;
  }

  .score.wide text {
    font-size: 30px;
  }

  .score.wide text:first-child,
  .score.wide text:nth-child(2),
  .score.wide .name-of {
    font-size: 18px;
  }

  .score .loses {
    fill: var(--text-muted);
    font-weight: var(--weight-regular);
  }

  .end-of-line {
    text-anchor: end;
  }

  .end {
    fill: var(--text-strong);
  }

  .grip {
    fill: none;
    stroke: var(--text-muted);
    stroke-width: 1.5;
  }
</style>

<script lang="ts">
  // The plane of the two inputs: the points, the places where the neuron (or the small network)
  // answers 1, its lines, and whatever the learner holds in this scene.
  import Axes from '../kit/Axes.svelte'
  import { num, short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import Plot from '../kit/Plot.svelte'
  import { View, type Box } from '../kit/view'
  import Points from '../linear-regression/Points.svelte'
  import { START } from '../types'
  import Hidden from './Hidden.svelte'
  import { answer, borders, clip, CLOUD, CROSS, layered, lit, PART_A, PART_B, rect, slanted, sumOf, zeroLine, FIRST, type Neuron, type Vec } from './math'
  import { LINE_MAX, type NeuronModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: NeuronModel; words: Words } = $props()

  const scene = $derived(model.scene)
  /** The window of each scene, both axes alike: as tight as its points and handles allow. */
  const range = $derived<readonly [number, number]>(scene === 'turn' ? [-2.5, 3.5] : scene === START ? [-2.8, 2.8] : [-3.2, 3.2])
  const kinds = $derived(scene === 'turn' ? CLOUD : CROSS)
  const marked = $derived(scene === 'turn' || scene === 'three' || (scene === START && model.guessed))

  /** The square of the third neuron takes a side of the drawing, the longer one. */
  function frames(box: Box): { main: Box; inset: Box | null } {
    if (scene !== 'three') return { main: box, inset: null }
    const beside = box.width >= box.height * 0.95
    const size = Math.round(Math.min(230, beside ? box.width * 0.34 : box.height * 0.4))
    if (beside) {
      const top = box.top + Math.max(0, (box.height - size - 30) / 2)
      return { main: { ...box, width: box.width - size - 12 }, inset: { left: box.width - size - 6, top, width: size, height: size + 30 } }
    }
    const height = box.height - size - 40
    return { main: { ...box, height }, inset: { left: (box.width - size) / 2, top: height + 6, width: size, height: size + 30 } }
  }

  const viewOf = (box: Box) => new View(range, range, box, true)
  const at = (v: View, [x, y]: Vec) => `${v.sx(x).toFixed(1)} ${v.sy(y).toFixed(1)}`
  const area = (v: View, polygon: readonly Vec[]) => (polygon.length > 2 ? `M${polygon.map((p) => at(v, p)).join('L')}Z` : '')
  const stroke = (v: View, [p, q]: [Vec, Vec]) => `M${at(v, p)}L${at(v, q)}`

  /** Where one neuron answers 1. */
  function side(v: View, n: Neuron): string {
    const window = rect(v.x, v.y)
    if (!n[0] && !n[1]) return n[2] > 0 ? area(v, window) : ''
    return area(v, clip(window, (p) => sumOf(n, p)))
  }

  /** A place near one end of a line, inside the drawing, for its name. */
  function nameAt(v: View, n: Neuron, end: 0 | 1): [number, number] | null {
    const segment = zeroLine(n, [v.x[0] + 0.35, v.x[1] - 0.35], [v.y[0] + 0.45, v.y[1] - 0.45])
    if (!segment) return null
    const sorted = [...segment].sort((p, q) => p[0] - q[0])
    return [v.sx(sorted[end][0]), Math.max(v.box.top + 16, v.sy(sorted[end][1]))]
  }

  /** The arrow of the two weights: it starts on the line and looks to where the answer is 1. */
  function weights(v: View) {
    const [w1, w2, b] = model.knobs
    const length = Math.hypot(w1, w2)
    if (!length) return null
    const x = v.sx((-b * w1) / length ** 2)
    const y = v.sy((-b * w2) / length ** 2)
    const reach = Math.min(52, v.box.height / 4)
    return `M${x} ${y}l${(w1 / length) * reach} ${(-w2 / length) * reach}`
  }

  const answered = $derived.by((): ((p: Vec) => 0 | 1) => {
    if (scene === 'turn') return (p) => answer(model.knobs, p)
    if (scene === 'three') return layered(slanted(model.lines[0]), slanted(model.lines[1]), model.third)
    return (p) => answer(model.sweeping, p)
  })
  const wrong = $derived(marked ? [...kinds.yes.filter((p) => !answered(p)), ...kinds.no.filter((p) => answered(p))] : [])
  const LINES = ['A', 'B'] as const
</script>

<Plot label={words.plane} controls={scene === 'turn' || scene === 'bend' || scene === 'three'}>
  {#snippet children(box)}
    {@const { main, inset } = frames(box)}
    {@const v = viewOf(main)}
    <Axes view={v} x="x₁" y="x₂" every={60} everyY={52} />

    {#if scene === START && model.guessed}
      {@const line = zeroLine(model.sweeping, v.x, v.y)}
      <path class="yes" d={side(v, model.sweeping)} />
      {#if line}<Line d={stroke(v, line)} tone={2} />{/if}
    {:else if scene === 'sum' && model.done}
      {@const line = zeroLine(FIRST, v.x, v.y)}
      <path class="yes" d={side(v, FIRST)} />
      {#if line}<Line d={stroke(v, line)} tone={2} />{/if}
    {:else if scene === 'turn'}
      {@const line = zeroLine(model.knobs, v.x, v.y)}
      <path class="yes" d={side(v, model.knobs)} />
      {#if line}<Line d={stroke(v, line)} tone={2} />{/if}
    {:else if scene === 'bend'}
      {#each [PART_A, PART_B] as part, i (i)}
        {@const line = zeroLine(part, v.x, v.y)}
        {@const name = nameAt(v, part, i === 0 ? 0 : 1)}
        {#if line}<Line d={stroke(v, line)} width={1.5} dashed faint />{/if}
        {#if name}<Label x={name[0]} y={name[1]} text={LINES[i]} quiet />{/if}
      {/each}
      {#if model.bent}
        {#each lit(PART_A, PART_B, model.mix, rect(v.x, v.y)) as piece, i (i)}
          <path class="yes" d={area(v, piece)} />
        {/each}
        {#each borders(PART_A, PART_B, model.mix, v.x, v.y) as piece, i (i)}
          <Line d={stroke(v, piece)} tone={2} />
        {/each}
      {:else}
        {@const line = zeroLine(model.one, v.x, v.y)}
        <path class="yes" d={side(v, model.one)} />
        {#if line}<Line d={stroke(v, line)} tone={2} />{/if}
      {/if}
    {:else if scene === 'three'}
      {@const a = slanted(model.lines[0])}
      {@const b = slanted(model.lines[1])}
      {#each lit(a, b, model.third, rect(v.x, v.y)) as piece, i (i)}
        <path class="yes" d={area(v, piece)} />
      {/each}
      {#each [a, b] as n, i (i)}
        {@const line = zeroLine(n, v.x, v.y)}
        {#if line}<Line d={stroke(v, line)} tone={2} />{/if}
      {/each}
    {/if}

    {#each wrong as [x, y] (`${x},${y}`)}
      <circle class="miss" cx={v.sx(x)} cy={v.sy(y)} r="14" />
    {/each}
    {#if scene !== 'sum' && scene !== 'bend'}
      <Points view={v} points={kinds.yes} r={8} />
      <Points view={v} points={kinds.no} r={8} hollow />
    {/if}

    {#if scene === 'turn'}
      {@const arrow = weights(v)}
      {#if arrow}<Line d={arrow} tone={1} arrow />{/if}
    {/if}

    {#if scene === 'sum'}
      {#each model.zeros as [x, y] (`${x},${y}`)}
        <circle class="zero" cx={v.sx(x)} cy={v.sy(y)} r="6" />
      {/each}
      {#if model.done}
        {@const name = nameAt(v, FIRST, 1)}
        {#if name}<Label x={name[0] + 12} y={name[1]} text={words.zeroLine} tone={2} anchor="start" within={main.width} />{/if}
      {/if}
      {@const [px, py] = model.probe}
      <Label x={v.sx(px)} y={v.sy(py) + (py > 2.4 ? 42 : -32)} text="s = {short(model.sum, 1)}" tone={2} within={main.width} />
      <Handle
        view={v}
        x={px}
        y={py}
        tone="ink"
        axis="both"
        label={words.point}
        value={px}
        min={-3}
        max={3}
        text={words.pointAt(num(px, 1), num(py, 1))}
        fresh={!model.touched}
        onmove={(x, y) => model.moveProbe(x, y)}
        onnudge={(dx, dy) => model.nudgeProbe(dx, dy)}
      />
    {/if}

    {#if scene === 'three'}
      {#each model.lines as t, i (i)}
        {@const away = i === 0 ? -0.9 : 0.9}
        {@const x = t / 2 + away}
        {@const y = t / 2 - away}
        <Handle
          view={v}
          {x}
          {y}
          tone={2}
          axis="both"
          label={i === 0 ? words.lineA : words.lineB}
          value={t}
          min={-LINE_MAX}
          max={LINE_MAX}
          text={words.lineAt(LINES[i], short(t, 1))}
          fresh={!model.touched}
          onmove={(px, py) => model.moveLine(i as 0 | 1, px + py)}
          onnudge={(dx, dy) => model.moveLine(i as 0 | 1, t + 0.5 * (dx || dy))}
        />
        <Label x={v.sx(x) + 20} y={v.sy(y) - 14} text={LINES[i]} tone={2} />
      {/each}
      {#if inset}<Hidden {model} {words} frame={inset} />{/if}
    {/if}
  {/snippet}
</Plot>

<style>
  .yes {
    fill: var(--link-2);
    opacity: 0.14;
  }

  .miss {
    fill: none;
    stroke: var(--danger);
    stroke-width: 2;
    stroke-dasharray: 3 4;
  }

  .zero {
    fill: var(--surface-sunken);
    stroke: var(--link-2);
    stroke-width: 3;
  }
</style>

<script lang="ts">
  // What the third neuron sees: not the point, only the two answers. Every point lands in a corner
  // of this square, and there the third neuron draws its own line.
  import { short } from '../kit/format'
  import Label from '../kit/Label.svelte'
  import Line from '../kit/Line.svelte'
  import { View, type Box } from '../kit/view'
  import Points from '../linear-regression/Points.svelte'
  import { answer, clip, CROSS, rect, slanted, zeroLine, type Vec } from './math'
  import type { NeuronModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words, frame }: { model: NeuronModel; words: Words; frame: Box } = $props()

  const RANGE = [-0.45, 1.45] as const
  const CORNERS: readonly Vec[] = [[0, 0], [1, 0], [0, 1], [1, 1]]

  const view = $derived(new View(RANGE, RANGE, { left: frame.left + 18, top: frame.top + 38, width: frame.width - 26, height: frame.width - 26 }, true))
  const path = (p: readonly Vec[]) => (p.length > 2 ? `M${p.map(([x, y]) => `${view.sx(x)} ${view.sy(y)}`).join('L')}Z` : '')

  const segment = $derived(zeroLine(model.third, view.x, view.y))
  const shaded = $derived.by(() => {
    const window = rect(view.x, view.y)
    const [a, b, c] = model.third
    if (!a && !b) return c > 0 ? path(window) : ''
    return path(clip(window, ([x, y]) => a * x + b * y + c))
  })

  /** Which kinds of points sit in each corner. */
  const corners = $derived.by(() => {
    const neurons = [slanted(model.lines[0]), slanted(model.lines[1])]
    const lands = (p: Vec): Vec => [answer(neurons[0], p), answer(neurons[1], p)]
    return CORNERS.map((corner) => {
      const here = (p: Vec) => lands(p).every((v, i) => v === corner[i])
      const yes = CROSS.yes.some(here)
      const no = CROSS.no.some(here)
      const says = answer(model.third, corner)
      return { corner, yes, no, wrong: (yes && !says) || (no && !!says) }
    })
  })
</script>

<g aria-hidden="true">
  <rect class="ground" x={frame.left} y={frame.top} width={frame.width} height={frame.width + 30} rx="12" />
  <Label x={frame.left + frame.width / 2} y={frame.top + 20} text={words.seen} within={frame.left + frame.width} grounded />
  <path class="yes" d={shaded} />
  {#each [0, 1] as v (v)}
    <path class="hair" d="M{view.sx(v)} {view.sy(RANGE[0])}V{view.sy(RANGE[1])}M{view.sx(RANGE[0])} {view.sy(v)}H{view.sx(RANGE[1])}" />
    <Label x={view.sx(v)} y={view.sy(RANGE[0]) + 1} text={short(v, 0)} quiet grounded />
    <Label x={view.sx(RANGE[0]) - 7} y={view.sy(v) + 5} text={short(v, 0)} quiet grounded />
  {/each}
  <Label x={view.sx(0.5)} y={view.sy(RANGE[0]) + 1} text="A" grounded />
  <Label x={view.sx(RANGE[0]) - 7} y={view.sy(0.5) + 5} text="B" grounded />
  {#if segment}<Line d="M{view.sx(segment[0][0])} {view.sy(segment[0][1])}L{view.sx(segment[1][0])} {view.sy(segment[1][1])}" tone={2} />{/if}
  {#each corners as { corner, yes, no, wrong } (corner.join())}
    {#if no}<Points {view} points={[corner]} hollow r={yes ? 10 : 7} />{/if}
    {#if yes}<Points {view} points={[corner]} r={no ? 5 : 7} />{/if}
    {#if wrong}<circle class="miss" cx={view.sx(corner[0])} cy={view.sy(corner[1])} r="14" />{/if}
  {/each}
</g>

<style>
  .ground {
    fill: var(--surface-raised);
  }

  .yes {
    fill: var(--link-2);
    opacity: 0.14;
  }

  .hair {
    fill: none;
    stroke: var(--line-strong);
  }

  .miss {
    fill: none;
    stroke: var(--danger);
    stroke-width: 2;
    stroke-dasharray: 3 4;
  }
</style>

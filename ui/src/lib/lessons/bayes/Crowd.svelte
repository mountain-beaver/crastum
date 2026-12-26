<script lang="ts">
  // The thousand dots. A test sends the positive ones aside, where they are counted.
  import { num } from '../kit/format'
  import { mix } from '../kit/motion.svelte'
  import Plot from '../kit/Plot.svelte'
  import type { Box } from '../kit/view'
  import { blocks, grid, KINDS, people, type Kind } from './crowd'
  import { PEOPLE } from './math'
  import type { BayesModel } from './model.svelte'
  import type { Words } from './words'

  interface Props {
    model: BayesModel
    words: Words
    /** What the controls take beyond the foot of the plot. */
    extra: number
  }

  let { model, words, extra }: Props = $props()

  const persons = $derived(people(model.counts, model.second))
  const u = $derived(model.aside.value)
  const w = $derived(model.asideAgain.value)
  const full = (n: number) => num(n, 0)

  interface Heading {
    text: string
    have?: string
    alarms?: string
    missed?: string
  }

  const headings = $derived.by((): Heading[] => {
    const c = model.counts
    const s = model.second
    if (!model.tested) return [{ text: words.everyone(full(PEOPLE)), have: words.have(full(c.sick)) }]
    const negative = { text: words.negative(full(PEOPLE - model.positive)), missed: words.missed(full(c.missed)) }
    if (!model.twice) return [{ text: words.positive(full(model.positive)), have: words.have(full(c.found)), alarms: words.alarms(full(c.false)) }, negative]
    return [
      { text: words.twice(full(s.found + s.false)), have: words.have(full(s.found)), alarms: words.alarms(full(s.false)) },
      { text: words.once(full(model.positive - s.found - s.false)) },
      negative,
    ]
  })

  function scene(box: Box) {
    const top = box.height > 420 ? 104 : 66
    const head = box.height > 420 ? 26 : 18
    const field = { left: 14, top, width: box.width - 28, height: box.height - top - extra - 4 }
    const g = grid(field, head)
    const positive = model.positive
    const twice = model.second.found + model.second.false
    const crowd = blocks([PEOPLE], top, head, g.columns, g.cell)
    const one = blocks([positive, PEOPLE - positive], top, head, g.columns, g.cell)
    const two = blocks([twice, positive - twice, PEOPLE - positive], top, head, g.columns, g.cell)
    const place = (block: number, at: number, tops: number[]) => [g.left + ((at % g.columns) + 0.5) * g.cell, tops[block] + head + (Math.floor(at / g.columns) + 0.5) * g.cell]
    const r = g.cell * 0.36
    const dots: Record<Kind, string> = { found: '', missed: '', false: '', clear: '' }
    for (const p of persons) {
      const a = place(0, p.one, crowd)
      const b = place(p.two[0], p.two[1], one)
      const c = place(p.three[0], p.three[1], two)
      const x = mix(mix(a[0], b[0], u), c[0], w)
      const y = mix(mix(a[1], b[1], u), c[1], w)
      dots[p.kind] += `M${(x - r).toFixed(1)} ${y.toFixed(1)}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`
    }
    return { dots, head, left: g.left, tops: !model.tested ? crowd : model.twice ? two : one }
  }

  /** Which dots matter for the share on screen. */
  function faded(kind: Kind): boolean {
    if (model.scene !== 'reverse') return false
    return model.base === 'have' ? kind === 'false' || kind === 'clear' : kind === 'missed' || kind === 'clear'
  }
</script>

<Plot label={words.picture} controls>
  {#snippet children(box)}
    {@const s = scene(box)}
    <g aria-hidden="true">
      {#each KINDS as kind (kind)}
        <path class={kind} class:tested={model.tested} class:faded={faded(kind)} d={s.dots[kind]} />
      {/each}
      {#each headings as h, i (i)}
        <text x={box.width < 500 ? 12 : s.left} y={s.tops[i] + s.head - 6}>
          {h.text}{#if h.have}<tspan class="have" dx="10">{h.have}</tspan>{/if}{#if h.alarms}<tspan class="alarms" dx="10">{h.alarms}</tspan>{/if}{#if h.missed}<tspan class="have" dx="10">{h.missed}</tspan>{/if}
        </text>
      {/each}
    </g>
  {/snippet}
</Plot>

<style>
  .found,
  .missed,
  .false.tested {
    fill: var(--link-1);
  }

  .missed.tested {
    fill: none;
    stroke: var(--link-1);
    stroke-width: 1.2;
  }

  .false.tested {
    fill: var(--link-2);
  }

  .clear,
  .false:not(.tested) {
    fill: var(--text-muted);
    opacity: 0.65;
  }

  path.faded {
    opacity: 0.14;
  }

  text {
    fill: var(--text-strong);
    font-size: 13px;
    font-weight: var(--weight-medium);
    font-variant-numeric: tabular-nums;
    stroke: var(--surface-sunken);
    stroke-width: 4;
    paint-order: stroke;
  }

  .have {
    fill: var(--link-1);
  }

  .alarms {
    fill: var(--link-2);
  }
</style>

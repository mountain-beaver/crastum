<script lang="ts">
  // The map of counts: each word stands where its two numbers put it. Later the same words are
  // arrows from the corner, and their angles are compared.
  import { num, short } from '../kit/format'
  import Handle from '../kit/Handle.svelte'
  import { mix } from '../kit/motion.svelte'
  import Plot from '../kit/Plot.svelte'
  import type { View } from '../kit/view'
  import Arrow from '../vectors/Arrow.svelte'
  import { ZERO, type Vec } from '../vectors/plane'
  import { frame } from './frame'
  import { COUNTS, HIGH, WIDE } from './math'
  import type { MapModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words, extra }: { model: MapModel; words: Words; extra: number } = $props()

  type Name = keyof typeof COUNTS

  const START_WORDS: readonly Name[] = ['cat', 'bus', 'dog', 'tram']
  /** Where the name of a word goes, from its point: right or left of it, above or below. */
  const BESIDE: Readonly<Record<Name, readonly [dx: number, dy: number, anchor: 'start' | 'middle' | 'end']>> = {
    cat: [0, -12, 'middle'],
    dog: [6, 20, 'middle'],
    bus: [10, 16, 'start'],
    tram: [10, -6, 'start'],
    moped: [10, -6, 'start'],
    hamster: [0, -12, 'middle'],
    keyboard: [9, 20, 'start'],
  }

  /** Before the guess the words wait in a column. */
  function at(name: Name, i: number): Vec {
    const wait: Vec = [5.5, 7 - i * 1.6]
    const u = model.scene === 'start' ? model.placed.value : 1
    return [mix(wait[0], COUNTS[name][0], u), mix(wait[1], COUNTS[name][1], u)]
  }

  const shown = $derived(model.scene === 'start' || model.scene === 'company' ? START_WORDS : model.scene === 'angle' ? (['cat', 'moped'] as const) : (['hamster', 'keyboard'] as const))
  const unplaced = $derived(model.scene === 'start' && model.placed.value === 0)
  const held = $derived(model.scene === 'angle' ? words.kitten : words.glim)

  /** A quarter-circle mark of the angle between two arrows. */
  function arc(view: View, a: Vec, b: Vec, radius: number): string {
    const [from, to] = [Math.atan2(a[1], a[0]), Math.atan2(b[1], b[0])]
    const points = Array.from({ length: 25 }, (_, i) => from + ((to - from) * i) / 24)
    return points.map((t, i) => `${i ? 'L' : 'M'}${view.sx(radius * Math.cos(t)).toFixed(1)} ${view.sy(radius * Math.sin(t)).toFixed(1)}`).join('')
  }

  /** The name of the moving word stands right of it, and left of it near the right edge. */
  const aside = (view: View, p: Vec, gap: number) => ({ x: view.sx(p[0]) + (p[0] > 8 ? -gap : gap), 'text-anchor': p[0] > 8 ? 'end' : 'start' })

  /** The second number of the top strip: under the first on a large stage, else at its right. */
  const second = (box: { width: number }, wide: boolean) => (wide ? { x: 40, y: 76 } : { x: box.width - 14, y: 24, 'text-anchor': 'end' })

  const range = (to: number) => Array.from({ length: to + 1 }, (_, i) => i)
</script>

<Plot label={words.plot} controls={model.scene === 'texts'}>
  {#snippet children(box)}
    {@const f = frame(box, extra)}
    {@const v = f.view}
    <g class:wide={f.wide} aria-hidden="true">
      {#if !unplaced}
        <path class="hair" d={range(WIDE).map((x) => `M${v.sx(x)} ${v.sy(0)}V${v.sy(HIGH)}`).join('') + range(HIGH).map((y) => `M${v.sx(0)} ${v.sy(y)}H${v.sx(WIDE)}`).join('')} />
        <path class="axis" d="M{v.sx(0)} {v.sy(HIGH)}V{v.sy(0)}H{v.sx(WIDE)}" />
        {#each range(WIDE).filter((x) => x % 2 === 0) as x (x)}
          <text class="tick" x={v.sx(x)} y={v.sy(0) + (f.wide ? 18 : 14)} text-anchor="middle">{x}</text>
        {/each}
        {#each range(HIGH).filter((y) => y && y % 2 === 0) as y (y)}
          <text class="tick" x={v.sx(0) - 5} y={v.sy(y) + 4} text-anchor="end">{y}</text>
        {/each}
        <text class="name" x={v.sx(WIDE)} y={v.sy(0) + (f.wide ? 42 : 28)} text-anchor="end">{words.feed}</text>
        <text class="name" x={v.sx(0) - 8} y={v.sy(HIGH) - 8}>{words.repair}</text>
      {:else}
        <text class="name" x={v.sx(5.5)} y={v.sy(8.4)} text-anchor="middle">{words.unplaced}</text>
      {/if}

      {#if model.scene === 'angle'}
        <Arrow view={v} step={COUNTS.cat} width={3} />
        {#if model.toCat !== null}
          <Arrow view={v} step={model.point} tone={1} held />
          <path class="angle" d={arc(v, COUNTS.cat, model.point, 2.2)} />
        {/if}
      {:else if model.scene === 'texts'}
        <Arrow view={v} step={COUNTS.hamster} width={3} faint />
        <Arrow view={v} step={COUNTS.keyboard} width={3} faint />
        <Arrow view={v} step={model.mouse} tone={1} />
        <path class="angle" d={arc(v, COUNTS.hamster, model.mouse, 2.4)} />
        <path class="angle other" d={arc(v, model.mouse, COUNTS.keyboard, 2.8)} />
        <circle class="word" cx={v.sx(model.mouse[0])} cy={v.sy(model.mouse[1])} r="6" />
        <text class="mine" {...aside(v, model.mouse, 10)} y={v.sy(model.mouse[1]) - 8}>{words.mouse}</text>
      {/if}

      {#each shown as name, i (name)}
        {@const p = at(name, i)}
        {@const [dx, dy, anchor] = unplaced ? [0, -12, 'middle' as const] : BESIDE[name]}
        <circle class="word" class:other={model.scene !== 'start' && model.scene !== 'company'} cx={v.sx(p[0])} cy={v.sy(p[1])} r={f.wide ? 7 : 5} />
        <text class="label" x={v.sx(p[0]) + dx} y={v.sy(p[1]) + dy} text-anchor={anchor}>{words[name]}</text>
      {/each}

      {#if model.scene === 'angle'}
        <text class="mine" x={v.sx(model.point[0])} y={v.sy(model.point[1]) - 24} text-anchor="middle">{words.kitten}</text>
        <text class="top tone-2" x={f.wide ? 40 : 14} y={f.wide ? 46 : 24}>{model.toCat === null ? words.noDirection : words.alike(num(model.toCat, 2))}</text>
        <text class="top" {...second(box, f.wide)}>{words.apart(num(model.fromCat, 1))}</text>
      {:else if model.scene === 'company'}
        <text class="mine" {...aside(v, model.point, 12)} y={v.sy(model.point[1]) - 12}>{words.glim}</text>
        <text class="top tone-1" x={f.wide ? 40 : 14} y={f.wide ? 46 : 24}>{words.counts(words.glim, short(model.point[0], 1), short(model.point[1], 1))}</text>
      {:else if model.scene === 'texts'}
        <text class="top tone-2" x={f.wide ? 40 : 14} y={f.wide ? 46 : 24}>{words.to(words.hamster, num(model.toHamster, 2))}</text>
        <text class="top tone-2" {...second(box, f.wide)}>{words.to(words.keyboard, num(model.toKeyboard, 2))}</text>
      {/if}
    </g>

    {#if model.scene === 'company' || model.scene === 'angle'}
      <Handle
        view={v}
        x={model.point[0]}
        y={model.point[1]}
        tone={1}
        axis="both"
        label={words.held(held)}
        value={model.point[0]}
        min={ZERO[0]}
        max={WIDE}
        text={words.counts(held, short(model.point[0], 1), short(model.point[1], 1))}
        fresh={!model.touched}
        onmove={(x, y) => model.move([x, y])}
        onnudge={(dx, dy) => model.nudge(dx, dy)}
      />
    {/if}
  {/snippet}
</Plot>

<style>
  path {
    fill: none;
  }

  .hair {
    stroke: var(--line);
  }

  .axis {
    stroke: var(--line-strong);
    stroke-width: 1.5;
  }

  text {
    fill: var(--text-strong);
    stroke: var(--surface-sunken);
    stroke-width: 4;
    stroke-linejoin: round;
    paint-order: stroke;
    font-size: 13px;
    font-weight: var(--weight-medium);
    font-variant-numeric: tabular-nums;
  }

  .tick,
  .name {
    fill: var(--text-muted);
    font-weight: var(--weight-regular);
    font-size: 12px;
  }

  .mine {
    fill: var(--link-1);
  }

  .top {
    fill: var(--tone, var(--text-strong));
    font-size: 15px;
  }

  .word {
    fill: var(--link-1);
  }

  .word.other {
    fill: var(--text-muted);
  }

  .angle {
    stroke: var(--link-2);
    stroke-width: 2.5;
  }

  .angle.other {
    stroke-dasharray: 3 4;
  }

  .wide text {
    font-size: 19px;
  }

  .wide .tick,
  .wide .name {
    font-size: 16px;
  }

  .wide .top {
    font-size: 22px;
  }
</style>

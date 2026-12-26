<script lang="ts">
  // The one drawing of the lesson: points as buttons, lines between them, and, for the city, the
  // land and the bridges under the lines. It fills the room it gets.
  import Label from '../kit/Label.svelte'
  import type { Link, Point } from './math'
  import { nameOf } from './math'

  export interface Stroke {
    link: Link
    /** Gone over: in the colour of the way. */
    used?: boolean
    faint?: boolean
    label?: string
  }

  export interface Dot {
    point: Point
    aria: string
    badge?: string
    look?: 'used' | 'here' | 'picked' | 'waits'
    odd?: boolean
    mark?: string
  }

  interface Props {
    label: string
    strokes: readonly Stroke[]
    dots: readonly Dot[]
    /** How clearly the land of the city is seen, 0 to 1; its bridges with the lines they are. */
    land?: number
    decks?: readonly { link: Link; used: boolean }[]
    onpoint: (i: number) => void
  }

  let { label, strokes, dots, land = 0, decks = [], onpoint }: Props = $props()
  let width = $state(0)
  let height = $state(0)

  /** The part of the room that is drawn in: never much wider than high or the other way round. */
  const frame = $derived.by(() => {
    const w = Math.min(width, height * 1.75)
    const h = Math.min(height, width * 1.2)
    return { left: (width - w) / 2, top: (height - h) / 2, width: w, height: h }
  })
  const PAD = 24
  const px = (x: number) => frame.left + PAD + (x / 100) * Math.max(1, frame.width - 2 * PAD)
  const py = (y: number) => frame.top + PAD + (y / 100) * Math.max(1, frame.height - 2 * PAD)

  function path(link: Link, a: Point, b: Point) {
    if (!link.via) return `M${px(a.x)} ${py(a.y)}L${px(b.x)} ${py(b.y)}`
    const cx = 2 * link.via[0] - (a.x + b.x) / 2
    const cy = 2 * link.via[1] - (a.y + b.y) / 2
    return `M${px(a.x)} ${py(a.y)}Q${px(cx)} ${py(cy)} ${px(b.x)} ${py(b.y)}`
  }
  /** The middle of the curve, where its minutes are written. */
  const middle = (link: Link, a: Point, b: Point) => (link.via ? { x: link.via[0], y: link.via[1] } : { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 })

  // The banks, the island and the eastern land, in parts of the drawing: [left, top, right, bottom].
  const LANDS = [[-4, -10, 104, 22], [-4, 78, 104, 110], [13, 36, 58, 64], [68, 32, 104, 68]] as const
  /** A bridge lies across the water at the point its line bends through. */
  function deck({ via, a, b }: Link) {
    const [x, y] = via!
    const across = a === 0 && b === 3
    return across ? { x1: px(58), y1: py(y), x2: px(68), y2: py(y) } : y < 50 ? { x1: px(x), y1: py(22), x2: px(x), y2: py(x > 68 ? 32 : 36) } : { x1: px(x), y1: py(x > 68 ? 68 : 64), x2: px(x), y2: py(78) }
  }
</script>

<div class="drawing" bind:clientWidth={width} bind:clientHeight={height}>
  {#if width && height}
    <svg {width} {height} role="group" aria-label={label}>
      {#if land > 0.01}
        <g style:opacity={land} aria-hidden="true">
          {#each LANDS as [x1, y1, x2, y2] (x1 + y1 * 1000)}
            <rect class="land" x={px(x1)} y={py(y1)} width={px(x2) - px(x1)} height={py(y2) - py(y1)} rx="14" />
          {/each}
          {#each decks as bridge, i (i)}
            {@const d = deck(bridge.link)}
            <line class="deck" class:used={bridge.used} {...d} />
          {/each}
        </g>
      {/if}
      {#each strokes as stroke, i (i)}
        {@const a = dots[stroke.link.a].point}
        {@const b = dots[stroke.link.b].point}
        <path class="line" class:used={stroke.used} class:faint={stroke.faint} d={path(stroke.link, a, b)} aria-hidden="true" />
      {/each}
      {#each strokes as stroke, i (i)}
        {#if stroke.label}
          {@const m = middle(stroke.link, dots[stroke.link.a].point, dots[stroke.link.b].point)}
          <Label x={px(m.x)} y={py(m.y) + 5} text={stroke.label} tone={2} within={width} />
        {/if}
      {/each}
    </svg>
    {#each dots as dot, i (i)}
      <button
        type="button"
        class="dot {dot.look ?? ''}"
        class:odd={dot.odd}
        style:left="{px(dot.point.x)}px"
        style:top="{py(dot.point.y)}px"
        aria-label={dot.aria}
        aria-pressed={dot.look === 'picked' ? true : undefined}
        data-testid="point"
        onclick={() => onpoint(i)}
      >
        <span aria-hidden="true">{nameOf(i)}</span>
        {#if dot.badge !== undefined}<span class="badge" aria-hidden="true">{dot.badge}</span>{/if}
      </button>
    {/each}
  {/if}
</div>

<style>
  .drawing {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 0;
  }

  svg {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }

  .land {
    fill: var(--surface-raised);
    stroke: var(--line-strong);
  }

  .deck {
    stroke: var(--text-muted);
    stroke-width: 12;
  }

  .deck.used {
    stroke: var(--link-1);
  }

  .line {
    fill: none;
    stroke: var(--text-muted);
    stroke-width: 2.5;
    stroke-linecap: round;
  }

  .line.faint {
    stroke: var(--line-strong);
    stroke-width: 2;
  }

  .line.used {
    stroke: var(--link-1);
    stroke-width: 5;
  }

  .dot {
    position: absolute;
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    padding: 0;
    border: 2px solid var(--text-muted);
    border-radius: 50%;
    background: var(--surface-sunken);
    color: var(--text-strong);
    font: inherit;
    font-size: 16px;
    font-weight: var(--weight-semibold);
    transform: translate(-50%, -50%);
    cursor: pointer;
  }

  .dot.used {
    border-color: var(--link-1);
  }

  .dot.here {
    border-color: var(--link-1);
    background: var(--link-1);
    color: var(--surface-sunken);
  }

  .dot.picked {
    border-color: var(--text-strong);
    background: var(--pressed);
  }

  .dot.waits {
    border-color: var(--link-3);
    border-style: dashed;
    border-width: 3px;
  }

  .badge {
    position: absolute;
    top: -12px;
    right: -12px;
    min-width: 22px;
    padding: 1px 5px;
    border-radius: var(--radius-pill);
    background: var(--surface-raised);
    color: var(--link-2);
    font-size: var(--text-small);
    line-height: 1.3;
    font-variant-numeric: tabular-nums;
  }

  .odd .badge {
    outline: 2px solid var(--link-2);
  }

  .dot:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: 3px;
  }

  @media (max-width: 1099px) {
    .dot {
      width: 34px;
      height: 34px;
      font-size: 14px;
    }

    .badge {
      top: -10px;
      right: -12px;
      min-width: 18px;
      padding: 0 4px;
      font-size: 12px;
    }

    .deck {
      stroke-width: 9;
    }
  }

  @media (hover: hover) {
    .dot:not(.here):hover {
      background: var(--hover);
    }
  }
</style>

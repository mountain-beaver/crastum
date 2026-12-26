<script lang="ts">
  // The point of a model the learner holds: drag it, or focus it and use the arrow keys. A slider
  // for assistive technology. It reports places in world units; the model decides where it goes.
  import type { Tone } from './tone'
  import type { View } from './view'

  interface Props {
    view: View
    x: number
    y: number
    tone?: Tone
    /** What it is, and where it is now in words. */
    label: string
    value: number
    min: number
    max: number
    text: string
    /** The ways it can go: arrows beside it until it was moved once. */
    axis?: 'x' | 'y' | 'both'
    fresh?: boolean
    disabled?: boolean
    onmove: (x: number, y: number) => void
    /** Arrow keys: -1 or 1 on an axis, times 10 with Shift or Page keys; Home and End go to the ends. */
    onnudge: (dx: number, dy: number) => void
    /** Let go after a drag, or Enter and Space. */
    onrelease?: () => void
  }

  let { view, x, y, tone = 1, label, value, min, max, text, axis = 'x', fresh = false, disabled = false, onmove, onnudge, onrelease }: Props = $props()
  let held = $state(false)
  let grip = { x: 0, y: 0 }
  const px = $derived(view.sx(x))
  const py = $derived(view.sy(y))

  const ARROWS = { x: 'M-20 -5l-5 5l5 5M20 -5l5 5l-5 5', y: 'M-5 -20l5 -5l5 5M-5 20l5 5l5 -5' }

  function place(e: PointerEvent & { currentTarget: SVGGElement }) {
    const r = e.currentTarget.ownerSVGElement!.getBoundingClientRect()
    return { x: e.clientX - r.left, y: e.clientY - r.top }
  }

  function down(e: PointerEvent & { currentTarget: SVGGElement }) {
    if (disabled || e.button !== 0) return
    e.preventDefault()
    e.currentTarget.setPointerCapture(e.pointerId)
    e.currentTarget.focus({ preventScroll: true })
    const p = place(e)
    grip = { x: p.x - px, y: p.y - py }
    held = true
  }

  function move(e: PointerEvent & { currentTarget: SVGGElement }) {
    if (!held) return
    const p = place(e)
    onmove(view.ix(p.x - grip.x), view.iy(p.y - grip.y))
  }

  function up() {
    if (!held) return
    held = false
    onrelease?.()
  }

  const KEYS: Readonly<Record<string, readonly [number, number]>> = {
    ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1],
    PageUp: [10, 10], PageDown: [-10, -10], Home: [-1e4, -1e4], End: [1e4, 1e4],
  }

  function keydown(e: KeyboardEvent) {
    if (disabled || e.ctrlKey || e.metaKey || e.altKey) return
    if ((e.key === 'Enter' || e.key === ' ') && onrelease) {
      e.preventDefault()
      if (!e.repeat) onrelease()
      return
    }
    const key = KEYS[e.key]
    if (!key) return
    e.preventDefault()
    const times = e.shiftKey && e.key.startsWith('Arrow') ? 10 : 1
    onnudge(key[0] * times, key[1] * times)
  }
</script>

<g
  class="handle tone-{tone}"
  class:held
  class:disabled
  role="slider"
  tabindex={disabled ? -1 : 0}
  aria-label={label}
  aria-valuenow={Number(value.toFixed(3))}
  aria-valuemin={min}
  aria-valuemax={max}
  aria-valuetext={text}
  aria-disabled={disabled ? 'true' : undefined}
  data-testid="handle"
  transform="translate({px.toFixed(2)} {py.toFixed(2)})"
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  onkeydown={keydown}
>
  <circle class="hit" r="24" />
  <circle class="ring" r="16" />
  {#if fresh && !disabled}
    <path class="ways" d={axis === 'both' ? ARROWS.x + ARROWS.y : ARROWS[axis]} />
  {/if}
  <circle class="dot" r="9" />
</g>

<style>
  .handle {
    cursor: grab;
    outline: none;
    touch-action: none;
  }

  .held {
    cursor: grabbing;
  }

  .disabled {
    cursor: default;
    touch-action: auto;
  }

  .hit {
    fill: transparent;
  }

  .ring {
    fill: var(--tone);
    opacity: 0;
    transition: opacity var(--fade-fast) var(--ease-out);
  }

  .held .ring {
    opacity: 0.24;
  }

  .handle:focus-visible .ring {
    fill: none;
    stroke: var(--focus-ring);
    stroke-width: 2;
    opacity: 1;
  }

  .ways {
    fill: none;
    stroke: var(--text-muted);
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .dot {
    fill: var(--tone);
    stroke: var(--surface-sunken);
    stroke-width: 2;
  }

  @media (hover: hover) {
    .handle:not(.disabled):hover .ring {
      opacity: 0.24;
    }

    .handle:focus-visible:hover .ring {
      opacity: 1;
    }
  }
</style>

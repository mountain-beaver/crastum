<script lang="ts">
  // Words in place, readable over any line: the ground of the stage is drawn around the letters.
  import type { Tone } from './tone'

  interface Props {
    x: number
    y: number
    text: string
    tone?: Tone
    anchor?: 'start' | 'middle' | 'end'
    /** Keeps the words inside this width of the drawing. */
    within?: number
    quiet?: boolean
    /** Drawn over a filled ground, not over the stage. */
    grounded?: boolean
  }

  let { x, y, text, tone = 'ink', anchor = 'middle', within, quiet = false, grounded = false }: Props = $props()
  let el: SVGTextElement | undefined = $state()
  let length = $state(0)
  $effect(() => {
    void text
    length = el?.getComputedTextLength?.() ?? 0
  })
  const start = $derived(anchor === 'start' ? x : anchor === 'end' ? x - length : x - length / 2)
  const at = $derived(within ? Math.max(10, Math.min(within - 10 - length, start)) : start)
</script>

<text class="tone-{tone}" class:quiet class:grounded bind:this={el} x={at} {y} aria-hidden="true">{text}</text>

<style>
  text {
    fill: var(--tone);
    stroke: var(--surface-sunken);
    stroke-width: 5;
    stroke-linejoin: round;
    paint-order: stroke;
    font-size: 14px;
    text-rendering: geometricPrecision;
    font-weight: var(--weight-medium);
    font-variant-numeric: tabular-nums;
  }

  .grounded {
    stroke: var(--surface-raised);
  }

  .quiet {
    fill: var(--text-muted);
    font-weight: var(--weight-regular);
  }
</style>

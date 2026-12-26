<script lang="ts">
  // One stroke of a drawing: a curve (`view.path`), a segment, a trail. `tone` says what it means.
  import type { Tone } from './tone'

  interface Props {
    d: string
    tone?: Tone
    width?: number
    dashed?: boolean
    /** A line about what was or will be. */
    faint?: boolean
    /** An arrow head at the end; the path must then end with a straight segment. */
    arrow?: boolean
  }

  let { d, tone = 'ink', width = 3, dashed = false, faint = false, arrow = false }: Props = $props()
  const uid = $props.id()
</script>

<g class="tone-{tone}" class:faint aria-hidden="true">
  {#if arrow}
    <marker id="{uid}-head" viewBox="0 0 10 10" refX="7" refY="5" markerWidth="4.5" markerHeight="4.5" orient="auto-start-reverse">
      <path class="head" d="M1 1L8 5L1 9" />
    </marker>
  {/if}
  <path class="line" {d} stroke-width={width} stroke-dasharray={dashed ? '3 7' : undefined} marker-end={arrow ? `url(#${uid}-head)` : undefined} />
</g>

<style>
  .line,
  .head {
    fill: none;
    stroke: var(--tone);
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .head {
    stroke-width: 2.2;
  }

  .faint {
    opacity: 0.42;
  }
</style>

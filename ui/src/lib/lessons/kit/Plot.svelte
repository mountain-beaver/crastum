<script lang="ts">
  // The drawing area of a model: an SVG that is exactly as large as the room it gets, one unit per
  // pixel, so text and handles keep their size on every screen. Draw inside the snippet; what goes
  // past the box still shows up to the edge of the stage, behind the controls.
  import './kit.css'
  import type { Snippet } from 'svelte'
  import type { Box } from './view'

  interface Props {
    /** What the drawing is, for a screen reader. */
    label: string
    /** Controls lie over the bottom of the drawing: the plot area ends above them. */
    controls?: boolean
    children: Snippet<[box: Box]>
  }

  let { label, controls = false, children }: Props = $props()
  let width = $state(0)
  let height = $state(0)
  const foot = $derived(controls ? (height < 420 ? 82 : 84) : 0)
  const box = $derived<Box>({ left: 0, top: 0, width: Math.max(1, width), height: Math.max(1, height - foot) })
</script>

<div class="plot" bind:clientWidth={width} bind:clientHeight={height}>
  {#if width && height}
    <svg {width} {height} viewBox="0 0 {width} {height}" role="group" aria-label={label}>
      {@render children(box)}
    </svg>
  {/if}
</div>

<style>
  .plot {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }

  svg {
    position: absolute;
    inset: 0;
    display: block;
    /* A finger on the drawing still scrolls the page; only the handles take the touch. */
    touch-action: pan-y;
    user-select: none;
    -webkit-user-select: none;
  }
</style>

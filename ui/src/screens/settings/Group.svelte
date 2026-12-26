<script lang="ts">
  // One group of settings: a small muted heading over a flat box whose rows share hairlines.
  // Never a box inside a box.
  import type { Snippet } from 'svelte'
  import './page.css'

  interface Props {
    title: string
    children: Snippet
    /** Hidden on touch screens (keyboard shortcuts, M12). */
    keyboardOnly?: boolean
    testid?: string
  }

  let { title, children, keyboardOnly = false, testid }: Props = $props()
  const uid = $props.id()
</script>

<section class="group" class:keyboard-only={keyboardOnly} aria-labelledby="{uid}-h" data-testid={testid}>
  <h2 class="group-title" id="{uid}-h">{title}</h2>
  <div class="group-box">
    {@render children()}
  </div>
</section>

<style>
  @media (pointer: coarse) {
    .keyboard-only {
      display: none;
    }
  }
</style>

<script lang="ts">
  // A button that shows what runs: a thin line of progress and the word for it. Both labels
  // share one cell, so the button keeps its width when they change.
  import { Button } from '../../../lib/ui'
  import type { HTMLButtonAttributes } from 'svelte/elements'

  interface Props extends Omit<HTMLButtonAttributes, 'onclick'> {
    label: string
    runningLabel: string
    running: boolean
    variant?: 'primary' | 'secondary' | 'quiet'
    size?: 'md' | 'sm'
    onclick: () => void
  }

  let { label, runningLabel, running, variant = 'secondary', size = 'md', onclick, ...rest }: Props = $props()
</script>

<Button
  {...rest}
  {variant}
  {size}
  class="run {running ? 'running' : ''}"
  aria-busy={running}
  aria-disabled={running}
  onclick={() => !running && onclick()}
>
  <span class="both"><span class:hidden={running}>{label}</span><span class:hidden={!running}>{runningLabel}</span></span>
</Button>

<style>
  .both {
    display: grid;
    justify-items: center;
  }

  .both > span {
    grid-area: 1 / 1;
  }

  .hidden {
    visibility: hidden;
  }

  .both :global(*) {
    min-width: 0;
  }

  /* A running button stays readable: the line and the word say that it is busy. */
  :global(.models .btn.run.running) {
    opacity: 1;
  }

  :global(.btn.run) {
    position: relative;
    overflow: hidden;
  }

  :global(.btn.run.running)::after {
    content: '';
    position: absolute;
    inset: auto 0 0 0;
    height: 2px;
    background: var(--success);
    transform-origin: left;
    animation: progress var(--dur-pulse) var(--ease-move) infinite;
  }

  @keyframes progress {
    from {
      transform: scaleX(0);
    }

    70% {
      transform: scaleX(1);
    }

    to {
      transform: scaleX(1);
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    :global(.btn.run.running)::after {
      animation: none;
    }
  }
</style>

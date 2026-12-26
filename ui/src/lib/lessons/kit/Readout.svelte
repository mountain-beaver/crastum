<script lang="ts">
  // The one number that matters now, large, in the corner of the stage.
  import type { Tone } from './tone'

  interface Props {
    label: string
    value: string
    tone?: Tone
    /** The corner already holds the name of the axis: one line lower. */
    below?: boolean
    /** Another place along the top, as a part of the width. */
    at?: string
  }

  let { label, value, tone = 'ink', below = false, at }: Props = $props()
</script>

<p class="readout tone-{tone}" class:below style:left={at} aria-hidden="true"><span>{label}</span><strong>{value}</strong></p>

<style>
  .readout {
    position: absolute;
    top: var(--space-6);
    left: 64px;
    z-index: 1;
    display: flex;
    flex-direction: column;
    pointer-events: none;
  }

  .below {
    top: 40px;
  }

  span {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  strong {
    color: var(--tone);
    font-size: 34px;
    font-weight: var(--weight-medium);
    line-height: 1.15;
    letter-spacing: var(--tracking-heading);
    font-variant-numeric: tabular-nums;
  }

  @media (max-width: 1099px) {
    .readout {
      top: var(--space-2);
      left: 48px;
    }

    .below {
      top: 28px;
    }

    strong {
      font-size: 24px;
    }
  }
</style>

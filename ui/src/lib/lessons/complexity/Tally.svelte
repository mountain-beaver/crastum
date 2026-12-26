<script lang="ts">
  // The counts of the picture, large, in its upper left corner: one or two of them.
  import type { Tone } from '../kit/tone'

  interface Count {
    label: string
    value: string
    tone: Tone
  }

  interface Note {
    text: string
    tone?: Tone
  }

  /** `wide`: the drawing under it takes the whole width, so on a low stage it is one short line. */
  let { counts, notes = [], wide = false }: { counts: readonly Count[]; notes?: readonly Note[]; wide?: boolean } = $props()
</script>

<div class="tally" class:wide aria-hidden="true">
  <div class="counts">
    {#each counts as count (count.label)}
      <p class="tone-{count.tone}"><span>{count.label}</span><strong>{count.value}</strong></p>
    {/each}
  </div>
  {#each notes as note, i (i)}<p class="note tone-{note.tone ?? 'none'}">{note.text}</p>{/each}
</div>

<style>
  .tally {
    position: absolute;
    top: var(--space-6);
    left: var(--space-6);
    z-index: 1;
    pointer-events: none;
  }

  .counts {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-8);
  }

  .counts p {
    display: flex;
    flex-direction: column;
  }

  span,
  .note {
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

  .note {
    font-variant-numeric: tabular-nums;
  }

  .note.tone-3 {
    color: var(--tone);
  }

  @media (max-width: 1099px) {
    .tally {
      top: var(--space-2);
      left: var(--page-gutter);
    }

    strong {
      font-size: 24px;
    }

    .wide {
      display: flex;
      flex-wrap: wrap;
      align-items: flex-end;
      column-gap: var(--space-4);
      right: var(--page-gutter);
    }

    .wide .note {
      padding-bottom: 3px;
    }

    .wide .counts {
      column-gap: var(--space-4);
    }
  }
</style>

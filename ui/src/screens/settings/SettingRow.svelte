<script lang="ts">
  // One setting: its name and one line of fact on the left, its control on the right edge. On a
  // narrow screen the control wraps under the text instead of squeezing it.
  import type { Snippet } from 'svelte'

  interface Props {
    title: string
    fact?: string
    control?: Snippet
    /** The mark the settings search scrolls to. */
    id?: string
    /** A control too wide to share the line on a phone takes the full width under the text. */
    wide?: boolean
  }

  let { title, fact, control, id, wide = false }: Props = $props()
</script>

<div class="setting" class:wide data-setting={id}>
  <div class="text">
    <p class="name">{title}</p>
    {#if fact}<p class="fact">{fact}</p>{/if}
  </div>
  {#if control}<div class="control">{@render control()}</div>{/if}
</div>

<style>
  .setting {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2) var(--space-4);
    padding: 14px var(--space-4);
  }

  .text {
    flex: 1 1 220px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .name {
    color: var(--text-strong);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
  }

  .fact {
    margin-top: 2px;
    color: var(--text-muted);
    font-size: 12.5px;
    line-height: 1.45;
  }

  .control {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-2);
    max-width: 100%;
    margin-left: auto;
  }

  @media (max-width: 649px) {
    .wide .control {
      flex: 1 0 100%;
    }

    .wide .control :global(.segmented) {
      display: flex;
      width: 100%;
    }

    .wide .control :global(.segmented button) {
      flex: 1 1 auto;
      white-space: normal;
    }
  }
</style>

<script lang="ts">
  // The rows of "Info" under a reply: who answered, the mode, the cost, and what was sent with
  // the question. Names and answers are untrusted text.
  import type { infoRows } from './reply-info'

  let { rows }: { rows: ReturnType<typeof infoRows> } = $props()

  /** Rows that hold several lines. */
  const LISTS = ['sent', 'missed', 'holds']
</script>

<dl class="rows">
  {#each rows as row (row.key)}
    <div class="row">
      <dt>{row.label}</dt>
      <dd>
        {#if LISTS.includes(row.key)}
          <ul class="sent">
            {#each row.values as value, i (i)}
              <li>{value}</li>
            {/each}
          </ul>
        {:else}
          {row.values[0]}
        {/if}
      </dd>
    </div>
  {/each}
</dl>

<style>
  .rows {
    display: grid;
    gap: var(--space-2);
    margin: 0;
  }

  /* A long label or large text leaves no room beside it: the value then takes the next line. */
  .row {
    display: grid;
    grid-template-columns: minmax(0, 38%) minmax(0, 1fr);
    overflow-wrap: anywhere;
    column-gap: var(--space-3);
    align-items: baseline;
  }

  .row dt {
    min-width: 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: 1.4;
  }

  .row dd {
    font-variant-numeric: tabular-nums;
    min-width: 0;
    margin: 0;
    color: var(--text);
    font-size: var(--text-meta);
    line-height: 1.4;
    overflow-wrap: anywhere;
  }

  @media (max-width: 23rem) {
    .row { grid-template-columns: minmax(0, 1fr); }
  }

  .sent {
    display: grid;
    gap: 2px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .sent li {
    position: relative;
    padding-left: 10px;
  }

  .sent li::before {
    content: '';
    position: absolute;
    top: 0.65em;
    left: 0;
    width: 3px;
    height: 3px;
    border-radius: var(--radius-pill);
    background: var(--text-muted);
  }
</style>

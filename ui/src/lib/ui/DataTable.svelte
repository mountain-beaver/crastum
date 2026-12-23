<script lang="ts" generics="R extends Record<string, string | number>">
  // Semantic table (D-26): caption, column headers with scope, optional row headers.
  // The wrapper is a focusable, labelled region so a wide table scrolls by keyboard.
  interface Column {
    key: keyof R & string
    label: string
    /** Right-aligned tabular numbers. */
    numeric?: boolean
  }

  interface Props {
    caption: string
    columns: Column[]
    rows: R[]
    /** Column whose cells are row headers (th scope=row). */
    rowHeader?: keyof R & string
    /** Hide the caption visually (it still names the table and the region). */
    hideCaption?: boolean
    /** Highlight the row at this index (the current state of a scene). */
    current?: number
  }

  let { caption, columns, rows, rowHeader, hideCaption = false, current }: Props = $props()
  const uid = $props.id()
</script>

<!-- A scrollable region must be reachable by keyboard (WCAG 2.1.1), hence tabindex on a labelled region. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="wrap" role="region" aria-labelledby="{uid}-caption" tabindex="0" data-testid="data-table">
  <table>
    <caption id="{uid}-caption" class:sr-only={hideCaption}>{caption}</caption>
    <thead>
      <tr>
        {#each columns as c (c.key)}
          <th scope="col" class:num={c.numeric}>{c.label}</th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each rows as r, i (i)}
        <tr class:current={i === current} aria-current={i === current ? 'true' : undefined}>
          {#each columns as c (c.key)}
            {#if c.key === rowHeader}
              <th scope="row" class:num={c.numeric}>{r[c.key]}</th>
            {:else}
              <td class:num={c.numeric}>{r[c.key]}</td>
            {/if}
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .wrap {
    max-width: 100%;
    overflow-x: auto;
    border: var(--border) solid var(--line);
    border-radius: var(--radius-md);
  }

  .wrap:focus-visible {
    outline-offset: 1px;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-nav);
  }

  caption {
    padding: var(--space-2) var(--space-3);
    color: var(--text-muted);
    font-size: var(--text-meta);
    text-align: left;
    caption-side: top;
  }

  th,
  td {
    padding: 6px var(--space-3);
    border-top: var(--border) solid var(--line);
    text-align: left;
    white-space: nowrap;
  }

  th {
    font-weight: var(--weight-medium);
  }

  thead th {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .num {
    text-align: right;
    font-family: var(--font-mono);
    font-size: var(--text-meta);
    font-variant-numeric: tabular-nums;
  }

  tr.current {
    background: var(--accent-soft);
  }
</style>

<script lang="ts">
  import Button from './Button.svelte'

  interface Props {
    /** What is missing: "No results yet". */
    title: string
    /** One line about what appears here. */
    line: string
    /** Optional action on the right (outline). Its label says what it starts (D7). */
    action?: { label: string; onclick: () => void }
  }

  let { title, line, action }: Props = $props()
</script>

<!-- D-55: one shared compact row for every empty state. -->
<div class="empty" data-testid="empty">
  <div class="text">
    <p class="title">{title}</p>
    <p class="line">{line}</p>
  </div>
  {#if action}
    <Button variant="secondary" size="sm" onclick={action.onclick}>{action.label}</Button>
  {/if}
</div>

<style>
  .empty {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    padding: var(--space-4);
    border: var(--border) dashed var(--line-strong);
    border-radius: var(--radius-lg);
  }

  .text {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .title {
    color: var(--text);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
  }

  .line {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  @media (max-width: 479px) {
    .empty {
      flex-direction: column;
      align-items: stretch;
    }
  }
</style>

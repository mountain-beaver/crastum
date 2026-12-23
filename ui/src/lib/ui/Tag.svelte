<script lang="ts">
  import type { Snippet } from 'svelte'

  interface Props {
    /** current: Current/Active · success: Done/Solved · warning: Required · neutral: Next/Locked/Preference. */
    tone?: 'neutral' | 'current' | 'success' | 'warning'
    children: Snippet
  }

  let { tone = 'neutral', children }: Props = $props()
</script>

<span class="tag {tone}">{@render children()}</span>

<style>
  .tag {
    display: inline-flex;
    align-items: center;
    height: 20px;
    padding: 0 7px;
    border-radius: var(--radius-xs);
    font-size: var(--text-tiny);
    font-weight: var(--weight-medium);
    letter-spacing: 0;
    white-space: nowrap;
    background: var(--tag-neutral-bg);
    color: var(--tag-neutral-text);
  }

  .current {
    background: var(--tag-current-bg);
    color: var(--tag-current-text);
  }

  .success {
    background: var(--tag-success-bg);
    color: var(--tag-success-text);
  }

  .warning {
    background: var(--tag-warning-bg);
    color: var(--tag-warning-text);
  }
</style>

<script lang="ts">
  // "Something else": the checks start at once; results and topic practice have their own pages.
  import { t } from '../../lib/i18n'
  import { kindLabel, practice } from './practice.svelte'

  let { onopen }: { onopen: (tab: 'training' | 'results') => void } = $props()

  const CHECKS = ['quick', 'mixed', 'exam'] as const
  const PAGES = ['results', 'training'] as const
</script>

<nav class="other" aria-label={t('practice.other.label')} data-testid="other-practice">
  <span>{t('practice.other.lead')}</span>
  {#each CHECKS as kind (kind)}
    <button type="button" data-testid="other-{kind}" onclick={() => practice.request({ kind })}>{kindLabel(kind)}</button>
  {/each}
  {#each PAGES as tab (tab)}
    <button type="button" data-testid="other-{tab}" onclick={() => onopen(tab)}>{t(`practice.${tab}.title`)}</button>
  {/each}
</nav>

<style>
  .other {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: center;
    gap: 0 var(--space-3);
    width: min(var(--start-max), 100% - 2 * var(--page-gutter));
    margin: auto auto 0;
    padding: var(--space-6) 0 var(--space-4);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  button {
    min-width: var(--hit);
    min-height: var(--hit);
    padding: 0 var(--space-1);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text);
    font-size: var(--text-meta);
    text-decoration: underline;
    text-decoration-color: var(--line-strong);
    text-underline-offset: 3px;
    cursor: pointer;
    transition: text-decoration-color var(--dur-fast) var(--ease-out);
  }

  /* Narrow: left to right from the column's edge, so it takes two lines, not three. */
  @media (max-width: 649px) {
    .other {
      justify-content: flex-start;
    }
  }

  @media (hover: hover) {
    button:hover {
      text-decoration-color: currentcolor;
    }
  }
</style>

<script lang="ts">
  // Who speaks: the Crastum mark, and quietly who answered (a model, or the offline script).
  import { t } from '../../lib/i18n'
  import BrandMark from '../../lib/ui/BrandMark.svelte'

  interface Props {
    source?: string | null
    title?: string
  }

  let { source = null, title }: Props = $props()
</script>

<span class="who">
  <BrandMark />
  <span>{t('app.name')}</span>
  {#if source}<span class="source truncate" data-testid="reply-source" {title}>{source}</span>{/if}
</span>

<style>
  .who {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    max-width: 100%;
    color: var(--text-strong);
    font-size: var(--text-nav);
    font-weight: var(--weight-semibold);
  }

  .source {
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-regular);
  }
</style>

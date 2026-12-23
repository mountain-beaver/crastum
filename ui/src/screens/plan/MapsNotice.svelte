<script lang="ts">
  // The maps of the built-in topics: being read, or not all of them readable (with a retry).
  import { t } from '../../lib/i18n'
  import { Button } from '../../lib/ui'
  import { topicMaps } from './overview.svelte'

  interface Props {
    /** Where focus goes when a retry works and the button leaves. */
    onread?: () => void
  }

  let { onread }: Props = $props()
  let retrying = $state(false)
  const reading = $derived(topicMaps.loading && Object.keys(topicMaps.maps).length === 0)

  async function retry() {
    if (retrying) return
    retrying = true
    await topicMaps.load()
    retrying = false
    if (!topicMaps.error) onread?.()
  }
</script>

{#if topicMaps.error || retrying}
  <div class="notice failed" data-testid="maps-error">
    <p class="error" role="alert">{topicMaps.error ? `${t('plan.map.error')} ${topicMaps.error}` : t('plan.map.loading')}</p>
    <Button size="sm" onclick={() => void retry()}>{t('action.retry')}</Button>
  </div>
{:else if reading}
  <p class="notice" role="status" data-testid="maps-loading">{t('plan.map.loading')}</p>
{/if}

<style>
  .notice {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .error {
    color: var(--danger);
  }
</style>

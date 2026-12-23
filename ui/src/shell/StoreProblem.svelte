<script lang="ts">
  // Shown in place of a screen when the learner's data could not be opened: a database from a
  // newer version, a damaged one, a folder without access. It says that nothing was lost.
  import type { ErrorMessage } from '../lib/data/errors'
  import { t } from '../lib/i18n'
  import { router } from '../lib/router/router.svelte'
  import { Button, PageHeading } from '../lib/ui'

  let { error }: { error: ErrorMessage } = $props()

  const body = $derived(error.code === 'corrupt' ? t('error.storeProblem.corrupt') : error.body)
</script>

<div class="problem" data-testid="store-problem" data-code={error.code}>
  <PageHeading text={error.title} />
  <p>{body}</p>
  <div class="actions">
    {#if error.retryable}
      <Button variant="primary" data-testid="store-problem-retry" onclick={() => location.reload()}>{t('error.storeProblem.retry')}</Button>
    {/if}
    <Button variant="secondary" onclick={() => router.go('settings')}>{t('error.storeProblem.settings')}</Button>
  </div>
</div>

<style>
  .problem {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    max-width: 560px;
    margin: 0 auto;
    padding: var(--space-12) var(--space-5);
  }

  p {
    color: var(--text);
    font-size: var(--text-body);
    line-height: var(--leading-body);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>

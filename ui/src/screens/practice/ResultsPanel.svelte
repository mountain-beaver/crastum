<script lang="ts">
  // Results: finished attempts, newest first; each opens its answers and explanations.
  import { relativeTime } from '../../lib/format'
  import { topicTitle } from '../../lib/data/topic-title'
  import { t } from '../../lib/i18n'
  import { Empty, Row } from '../../lib/ui'
  import { kindLabel, practice } from './practice.svelte'

  import { content } from '../../lib/bridge/content'

  const now = $derived(content.now())
</script>

{#if practice.results.length}
  <div class="rows">
    {#each practice.results as r (r.id)}
      <Row
        icon="clipboard-check"
        tone={r.result.score === r.result.total ? 'success' : 'neutral'}
        title={kindLabel(r.kind)}
        fact={t('practice.results.fact', { goal: r.topic === 'mixed' ? kindLabel('mixed') : topicTitle(r.topic, r.topic), when: relativeTime(new Date(r.at), now) })}
        tag={{
          label: t('practice.results.score', { score: r.result.score, total: r.result.total }),
          tone: r.result.score === r.result.total ? 'success' : 'neutral',
        }}
        onclick={() => practice.openRecap(r.id)}
      />
    {/each}
  </div>
{:else}
  <Empty
    title={t('practice.results.emptyTitle')}
    line={t('practice.results.emptyLine')}
    action={{ label: t('practice.results.emptyAction'), onclick: () => practice.request({ kind: 'quick' }) }}
  />
{/if}

<style>
  .rows {
    overflow: hidden;
    padding: 0 var(--space-2);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
  }

  .rows > :global(.row:last-child) {
    border-bottom: 0;
  }

  .rows :global(.tile.neutral) {
    background: var(--surface-sunken);
  }
</style>

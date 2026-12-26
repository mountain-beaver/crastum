<script lang="ts">
  // After the conversation: the offline script's quick questions, and, for a topic of the learner
  // that has no answer yet, built-in lessons close to it (D-61).
  import { content } from '../../lib/bridge/content'
  import { data } from '../../lib/data/app.svelte'
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Button, Icon } from '../../lib/ui'
  import { topicText } from '../lab/topic-text'
  import type { LessonPage } from './lesson-page.svelte'

  let { page }: { page: LessonPage } = $props()

  const talk = $derived(page.talk)
</script>

{#if talk.chips.length}
  <div class="offline" data-testid="offline-chips">
    <p class="note"><strong>{t('lesson.chat.offline')}</strong> {t('lesson.chat.offlineLine')}
      {#if data.host === 'native'}<button type="button" class="link" onclick={() => router.go('settings', 'models')}>{t('lesson.connect.action')}</button>{/if}
    </p>
    <div class="chips" role="group" aria-label={t('lesson.offline.chips')}>
      {#each talk.chips as c (c.id)}
        <Button size="sm" data-testid="offline-chip" data-chip={c.id} disabled={talk.phase !== 'idle'} onclick={() => void talk.ask(c.label, null)}>{c.label}</Button>
      {/each}
    </div>
  </div>
{/if}

{#if talk.closest.length}
  <div class="related">
    <p class="text">{t('lesson.own.closest')}</p>
    <ul class="closest" aria-label={t('lesson.own.closestLabel')}>
      {#each talk.closest as tp (tp.id)}
        {@const th = content.threads().find((x) => x.topic === tp.id)}
        {#if th}
          <li>
            <button type="button" class="closest-link" data-testid="closest-topic" data-topic={tp.id} onclick={() => router.openThread(th.id)}>
              <span class="closest-title">{topicText(tp.id).title}</span>
              <span class="closest-subject">{tp.subject === 'mine' ? t('shell.place.other') : t(`shell.subject.${tp.subject}`)}</span>
              <Icon name="arrow-right" />
            </button>
          </li>
        {/if}
      {/each}
    </ul>
  </div>
{/if}

<style>
  /* The offline script: honest about what it is, with questions it can answer. */
  .offline {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .note {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .note strong {
    color: var(--text);
    font-weight: var(--weight-medium);
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }

  .related {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin-bottom: calc(-1 * var(--space-2));
  }

  .text {
    color: var(--text);
    font-size: var(--text-body);
    line-height: var(--leading-body);
  }

  .closest {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin-top: var(--space-2);
  }

  .closest-link {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: 100%;
    min-height: 36px;
    padding: 0 10px;
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      border-color var(--dur-fast) var(--ease-out);
  }

  .closest-title {
    font-weight: var(--weight-medium);
  }

  .closest-subject {
    flex: 1;
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .closest-link :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
    color: var(--text-muted);
  }

  @media (hover: hover) {
    .closest-link:hover {
      border-color: var(--control-border-strong);
      background: var(--hover);
    }
  }

  @media (pointer: coarse) {
    .closest-link {
      min-height: var(--hit);
    }
  }
</style>

<script lang="ts">
  // A check left unfinished: Resume or Discard. Shown on the queue and on Practice by topic.
  import { t } from '../../lib/i18n'
  import { Button, Icon } from '../../lib/ui'
  import { kindLabel, practice } from './practice.svelte'

  interface Props {
    /** Opens the discard confirmation (owned by the screen). */
    ondiscard: () => void
  }

  let { ondiscard }: Props = $props()
  const paused = $derived(practice.attempt)
  let resume: HTMLButtonElement | undefined = $state()

  // After Exit, focus lands on the way back in (E8).
  $effect(() => {
    if (practice.focusTarget === 'resume' && resume) {
      resume.focus({ preventScroll: true })
      practice.focusTarget = null
    }
  })
</script>

{#if paused}
  <div class="paused" data-testid="paused-attempt">
    <span class="icon" aria-hidden="true"><Icon name="pause" /></span>
    <div class="text">
      <p class="title">{t('practice.paused.title', { kind: kindLabel(paused.kind) })}</p>
      <p class="fact">{t('practice.paused.fact', { n: Math.min(paused.status.cursor + 1, paused.status.total), total: paused.status.total })}</p>
    </div>
    <div class="buttons">
      <Button bind:element={resume} variant="primary" onclick={() => practice.resume()}>{t('practice.resume')}</Button>
      <Button variant="ghost" onclick={ondiscard}>{t('practice.discard')}</Button>
    </div>
  </div>
{/if}

<style>
  .paused {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3) var(--space-4);
    margin-bottom: var(--space-4);
    padding: var(--space-3) var(--space-4);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-lg);
  }

  .icon {
    display: grid;
    place-items: center;
    flex: none;
    width: 36px;
    height: 36px;
    border-radius: var(--radius-md);
    background: var(--tag-warning-bg);
    color: var(--warning);
  }

  .text {
    flex: 1;
    min-width: 160px;
  }

  .title {
    color: var(--text-strong);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
  }

  .fact {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>

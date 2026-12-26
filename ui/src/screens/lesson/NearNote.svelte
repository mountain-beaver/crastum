<script lang="ts">
  // Why the core did not take an answer as an attempt. Neither an error nor a success. It stays
  // mounted, so a note that appears is read.
  import type { NotAskedDetail } from '../../lib/bridge/wire'
  import { t } from '../../lib/i18n'

  let { why, say = '' }: { why: NotAskedDetail['why'] | null; say?: string } = $props()

  const text = $derived(
    why === 'other'
      ? t('lesson.answer.near.other', { say })
      : why === 'case'
        ? t('lesson.answer.near.case')
        : why === 'spelling'
          ? t('lesson.answer.near.spelling')
          : why === 'separator'
            ? t('lesson.answer.near.separator')
            : why === 'number'
              ? t('error.answer.number')
              : why === 'whole'
                ? t('error.answer.whole')
                : '',
  )
</script>

<p class="near" role="status" aria-live="polite" data-testid="near-note" data-why={why}>{text}</p>

<style>
  .near {
    color: var(--text);
    font-size: var(--text-small);
    line-height: var(--leading-body);
  }

  .near:not(:empty) {
    padding: var(--space-2) var(--space-3);
    color: var(--warning);
    border-radius: var(--radius-md);
    background: var(--surface-sunken);
  }

  /* Empty, it takes no room but stays in the tree. */
  .near:empty {
    margin-top: calc(-1 * var(--space-2));
  }
</style>

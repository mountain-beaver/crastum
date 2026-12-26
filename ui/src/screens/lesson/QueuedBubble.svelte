<script lang="ts">
  // A learner message waiting to send once the current tutor reply completes.
  import { t } from '../../lib/i18n'
  import { Icon, IconButton } from '../../lib/ui'
  import type { Attachment } from './state.svelte'

  interface Props {
    text: string
    attachment?: Attachment | null
    onback: () => void
  }

  let { text, attachment = null, onback }: Props = $props()
  const uid = $props.id()
</script>

<figure class="queued" data-testid="queued">
  {#if attachment}
    <p class="sent-attachment" title={attachment.text.slice(0, 400)}>
      <Icon name={attachment.kind === 'graph' ? 'chart-spline' : attachment.kind === 'notes' ? 'notebook-pen' : 'file-text'} />
      <span class="truncate">{attachment.label ?? attachment.text}</span>
    </p>
  {/if}
  <p class="bubble" aria-describedby="{uid}-caption">{text}</p>
  <figcaption class="meta">
    <span class="caption" id="{uid}-caption">{t('lesson.queue.after')}</span>
    <IconButton
      icon="x"
      size="sm"
      label={t('lesson.queue.back')}
      tip={false}
      data-testid="queued-back"
      onclick={onback}
    />
  </figcaption>
</figure>

<style>
  .queued {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: var(--space-1);
    margin: 0;
  }

  .bubble {
    align-self: flex-end;
    max-width: min(85%, 600px);
    margin: 0;
    padding: 10px var(--space-4);
    border: var(--border) dashed var(--line-strong);
    border-radius: var(--radius-xl);
    background: var(--surface-raised);
    color: var(--text-strong);
    font-size: var(--text-reading);
    line-height: 1.5;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .sent-attachment {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: min(85%, 600px);
    margin: 0;
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
  }

  .sent-attachment :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .meta {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    max-width: min(85%, 600px);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .caption {
    overflow-wrap: anywhere;
  }
</style>

<script lang="ts">
  // A message of the learner, with what was attached to it (C1: the learner on the right).
  import { Icon } from '../../lib/ui'
  import type { Attachment } from './state.svelte'

  interface Props {
    id?: string
    text: string
    attachment?: Attachment
    testid: string
  }

  let { id, text, attachment, testid }: Props = $props()
</script>

<div class="bubble-wrap" data-message-id={id}>
  {#if attachment}
    <p class="sent-attachment" title={attachment.text.slice(0, 400)}>
      <Icon name={attachment.kind === 'graph' ? 'chart-spline' : attachment.kind === 'notes' ? 'notebook-pen' : 'file-text'} />
      <span class="truncate">{attachment.label ?? attachment.text}</span>
    </p>
  {/if}
  {#if text}<p class="bubble" data-testid={testid}>{text}</p>{/if}
</div>

<style>
  .bubble {
    align-self: flex-end;
    max-width: min(85%, 600px);
    padding: 10px var(--space-4);
    border-radius: var(--radius-xl);
    background: var(--surface-raised);
    color: var(--text-strong);
    font-size: var(--text-reading);
    line-height: 1.5;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .bubble-wrap {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: var(--space-1);
  }

  .sent-attachment {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: min(85%, 600px);
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
  }

  .sent-attachment :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }
</style>

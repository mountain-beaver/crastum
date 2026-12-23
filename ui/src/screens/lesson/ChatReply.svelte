<script lang="ts">
  // One reply in the conversation, from the connected model or from the offline script: its text
  // with the checked visuals at the places the host gave them, then quiet actions; or why it
  // broke off. Drawings come only from the visual blocks the host checked, never from the text.
  import type { Snippet } from 'svelte'
  import type { PlacedVisual } from '../../lib/bridge/chat'
  import { reasonLine } from '../../lib/data/tutor-text'
  import { t } from '../../lib/i18n'
  import RichText from '../../lib/ui/RichText.svelte'
  import MessageActions from './MessageActions.svelte'
  import type { ChatMessage } from './state.svelte'
  import TutorName from './TutorName.svelte'
  import DiagramCard from './visuals/DiagramCard.svelte'
  import FunctionPlotCard from './visuals/FunctionPlotCard.svelte'
  import type { SceneBlock } from './visuals/scene'

  interface Props {
    message: ChatMessage
    /** Shown while nothing has arrived yet. */
    waiting: string
    onsave: (text: string) => Promise<boolean>
    /** The model card of a scene update (the screen knows which card is live). */
    scene: Snippet<[SceneBlock, string]>
    /** What to do about a reply that broke off; only the last reply of the conversation has it. */
    failure?: Snippet
    /** "Check understanding" among the actions of a finished reply. */
    check?: Snippet
  }

  let { message, waiting, onsave, scene, failure, check }: Props = $props()

  const chat = $derived(message.chat)
  const visuals: PlacedVisual[] = $derived(chat?.visuals ?? message.offline?.visuals ?? [])
  const busy = $derived(chat?.state === 'sending' || chat?.state === 'streaming')
  const done = $derived(!chat || chat.state === 'done')
  const source = $derived(message.offline ? t('lesson.chat.offline') : (chat?.label ?? null))

  /** The text up to each visual, the visual, and the rest. */
  const parts = $derived.by(() => {
    const out: { text: string; visual: PlacedVisual | null }[] = []
    let from = 0
    for (const v of visuals) {
      const at = Math.min(Math.max(v.at, from), message.text.length)
      out.push({ text: message.text.slice(from, at), visual: v })
      from = at
    }
    out.push({ text: message.text.slice(from), visual: null })
    return out
  })
</script>

<div class="reply" data-testid="tutor-reply" data-state={chat?.state ?? 'done'} data-code={chat?.code ?? undefined} data-source={message.offline ? 'offline' : 'model'}>
  <TutorName {source} title={message.offline ? t('lesson.chat.offlineLine') : undefined} />

  {#each parts as part, i (i)}
    {#if part.text.trim()}
      <RichText text={part.text} streaming={busy && i === parts.length - 1} testid={i === 0 ? 'reply-text' : undefined} />
    {/if}
    {#if part.visual}
      {#if part.visual.block.kind === 'scene_update'}
        {@render scene(part.visual.block, `${message.id}:${i}`)}
      {:else if part.visual.block.kind === 'function_plot'}
        <FunctionPlotCard block={part.visual.block} />
      {:else if part.visual.block.kind === 'svg'}
        <DiagramCard block={part.visual.block} />
      {/if}
    {/if}
  {/each}

  {#if busy && !message.text.trim()}
    <p class="thinking" data-testid="reply-waiting"><span class="pulse" aria-hidden="true"></span>{waiting}</p>
  {/if}
  {#if chat?.truncated}<p class="note" data-testid="reply-truncated">{t('lesson.chat.truncated')}</p>{/if}

  {#if done && message.text.trim()}
    <MessageActions text={message.text} label={source ?? ''} summary={chat?.summary ?? null} onsave={() => onsave(message.text)} {check} />
  {:else if chat && !busy && !done}
    {#if failure}
      {@render failure()}
    {:else}
      <p class="note">{chat.state === 'interrupted' ? t('lesson.chat.stopped') : reasonLine(chat.code)}</p>
    {/if}
  {/if}
</div>

<style>
  .reply {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  .thinking {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .pulse {
    width: 8px;
    height: 8px;
    border-radius: var(--radius-pill);
    background: var(--accent);
    animation: breathe var(--dur-pulse) var(--ease-move) infinite alternate;
  }

  @keyframes breathe {
    from {
      opacity: 0.35;
      transform: scale(0.8);
    }
    to {
      opacity: 1;
      transform: scale(1);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .pulse {
      animation: none;
    }
  }

  .note {
    color: var(--text-muted);
    font-size: var(--text-small);
  }
</style>

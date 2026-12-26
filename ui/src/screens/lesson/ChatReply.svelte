<script lang="ts">
  // One reply in the conversation, from the connected model or from the offline script: its text
  // with the checked visuals at the places the host gave them, then quiet actions; or why it
  // broke off. Drawings come only from the visual blocks the host checked, never from the text.
  import { tick, type Snippet } from 'svelte'
  import type { PlacedVisual } from '../../lib/bridge/chat'
  import { reasonLine } from '../../lib/data/tutor-text'
  import { t } from '../../lib/i18n'
  import { Button } from '../../lib/ui'
  import { plotLinks, stripMarks } from '../../lib/ui/meaning'
  import RichText from '../../lib/ui/RichText.svelte'
  import MessageActions from './MessageActions.svelte'
  import type { ChatMessage, LessonThread } from './state.svelte'
  import DiagramCard from './visuals/DiagramCard.svelte'
  import FunctionPlotCard from './visuals/FunctionPlotCard.svelte'
  import type { RedrawControls, RedrawFlow } from './visuals/redraw.svelte'
  import type { SceneBlock } from './visuals/scene'

  interface Props {
    message: ChatMessage
    /** Thread this reply belongs to (needed for redrawing a visual). */
    thread?: LessonThread
    /** Window-scoped redraw controller. */
    redraw?: RedrawFlow
    /** True when a connected model can answer a redraw request right now. */
    canRedraw?: boolean
    /** Shown while nothing has arrived yet. */
    waiting: string
    onsave: (text: string) => Promise<boolean>
    /** The model card of a scene update (the screen knows which card is live). */
    scene: Snippet<[SceneBlock, string]>
    /** What to do about a reply that broke off; only the last reply of the conversation has it. */
    failure?: Snippet
    /** "Just explain", right under a reply that waits for the learner's attempt. */
    explain?: Snippet
    /** "Check understanding" among the actions of a finished reply. */
    check?: Snippet
    repeat?: () => void
    suggestions?: Snippet
  }

  let { message, thread, redraw, canRedraw = false, waiting, onsave, scene, failure, explain, check, repeat, suggestions }: Props = $props()

  const chat = $derived(message.chat)
  const visuals: PlacedVisual[] = $derived(chat?.visuals ?? message.offline?.visuals ?? [])
  const busy = $derived(chat?.state === 'sending' || chat?.state === 'streaming')
  const done = $derived(!chat || chat.state === 'done')
  const modelDone = $derived(!message.offline && chat?.state === 'done')
  const allowRedraw = $derived(canRedraw && modelDone && !!thread && !!redraw)
  /** Copied and saved without the colour marks. */
  const plain = $derived(stripMarks(message.text))
  const source = $derived(message.offline ? t('lesson.chat.offline') : (chat?.label ?? null))

  /** The text up to each visual, the visual, and the rest. */
  const parts = $derived.by(() => {
    const out: { text: string; visual: PlacedVisual | null; pos: number }[] = []
    let from = 0
    for (let pos = 0; pos < visuals.length; pos++) {
      const v = visuals[pos]
      const at = Math.min(Math.max(v.at, from), message.text.length)
      out.push({ text: message.text.slice(from, at), visual: v, pos })
      from = at
    }
    out.push({ text: message.text.slice(from), visual: null, pos: -1 })
    return out
  })

  /** The button goes away while the drawing is made: the keyboard moves on to Stop. */
  function again(e: MouseEvent, controls?: RedrawControls) {
    const row = (e.currentTarget as HTMLElement).closest('.failed-visual')
    controls?.onredraw('missing')
    void tick().then(() => row?.querySelector<HTMLElement>('[data-testid=redraw-stop]')?.focus({ preventScroll: true }))
  }

  function visualControls(v: PlacedVisual, pos: number): { block: PlacedVisual['block']; controls?: RedrawControls } {
    const idx = v.index ?? pos
    const hasRedraw = v.block.kind !== 'failed' && !!v.redraw
    const showing: 'newer' | 'earlier' =
      v.redraw && redraw?.showingEarlier(message.id, idx, v.redraw) ? 'earlier' : 'newer'
    const block = v.redraw && showing === 'newer' ? v.redraw.block : v.block
    if (v.block.kind === 'scene_update' || !modelDone || !redraw || !thread) return { block }
    const state = redraw.stateOf(message.id, idx)
    if (!allowRedraw && state === 'idle' && !hasRedraw) return { block }
    return {
      block,
      controls: {
        state,
        // The host redraws the latest drawing, so the earlier one offers nothing.
        canRedraw: allowRedraw && showing === 'newer',
        hasRedraw,
        showing,
        ontoggle: () => v.redraw && redraw.toggle(message.id, idx, v.redraw),
        onredraw: (reason) => void redraw.start(thread, message.id, idx, reason),
        onstop: () => redraw.stop(message.id, idx),
      },
    }
  }
</script>

<div class="reply" data-message-id={message.id} data-testid="tutor-reply" data-state={chat?.state ?? 'done'} data-code={chat?.code ?? undefined} data-source={message.offline ? 'offline' : 'model'}>
  {#if source}<span class="sr-only" data-testid="reply-source">{source}</span>{/if}

  <span class="sr-only" role="status">{redraw?.drawn === message.id ? t('lesson.redraw.newer') : ''}</span>

  {#each parts as part, i (i)}
    {#if part.text.trim()}
      <RichText text={part.text} answer={message.text} partners={plotLinks(visuals)} streaming={busy && i === parts.length - 1} testid={i === 0 ? 'reply-text' : undefined} />
    {/if}
    {#if part.visual}
      {@const view = visualControls(part.visual, part.pos)}
      {#if view.block.kind === 'scene_update'}
        {@render scene(view.block, `${message.id}:${i}`)}
      {:else if view.block.kind === 'function_plot'}
        <FunctionPlotCard block={view.block} redraw={view.controls} />
      {:else if view.block.kind === 'svg'}
        <DiagramCard block={view.block} redraw={view.controls} streaming={busy} />
      {:else if view.block.kind === 'failed'}
        <div class="failed-visual" data-testid="visual-failed">
          <div class="failed-row">
            <p class="note">{t('lesson.visual.failed')}</p>
            {#if view.controls?.state === 'busy'}
              <span class="note" role="status" data-testid="redraw-busy">{t('lesson.redraw.busy')}</span>
              <Button variant="quiet" size="sm" data-testid="redraw-stop" onclick={view.controls.onstop}>{t('lesson.composer.stop')}</Button>
            {:else if view.controls?.canRedraw}
              <Button variant="quiet" size="sm" data-testid="visual-again" onclick={(e) => again(e, view.controls)}>{t('lesson.visual.again')}</Button>
            {/if}
          </div>
          {#if view.controls?.state === 'failed'}
            <p class="note" role="status" data-testid="redraw-failed">{t('lesson.redraw.failed')}</p>
          {/if}
        </div>
      {/if}
    {/if}
  {/each}

  {#if busy && !message.text.trim()}
    <p class="thinking" data-testid="reply-waiting"><span class="pulse" aria-hidden="true"></span>{waiting}</p>
  {/if}
  {#if chat?.truncated}<p class="note" data-testid="reply-truncated">{t('lesson.chat.truncated')}</p>{/if}

  {#if explain}<div>{@render explain()}</div>{/if}

  {#if done && message.text.trim()}
    <MessageActions text={plain} label={source ?? ''} summary={chat?.summary ?? null} onsave={() => onsave(plain)} {check} {repeat} {suggestions} />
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

  .failed-visual {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .failed-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .failed-row .note {
    margin: 0;
  }
</style>

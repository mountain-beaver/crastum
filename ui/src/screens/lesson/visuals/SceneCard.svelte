<script lang="ts">
  // The topic's interactive model inside the conversation: live, or folded to a button.
  import { tick, untrack, type Snippet } from 'svelte'
  import type { Topic } from '../../../lib/demo'
  import { t } from '../../../lib/i18n'
  import Icon from '../../../lib/icons/Icon.svelte'
  import { Button } from '../../../lib/ui'
  import Scene from '../Scene.svelte'
  import Stage from '../studio/Stage.svelte'
  import type { LessonThread } from '../state.svelte'
  import SceneTable from './SceneTable.svelte'
  import { sceneLabel, type ScenePicture } from './scene'
  import { Wheel } from './wheel.svelte'

  interface Props {
    topic: Topic
    thread: LessonThread
    /** This card shows the live model; every other card of the thread is folded. */
    live: boolean
    /** Slider value a folded card opens the model at. */
    at: number
    /** Folded card pressed: the screen makes this card the live one. */
    onreopen: () => void
    /** Attach the current values to the composer. */
    onattach?: () => void
    /** Ask the tutor about the current state (the wheel's own button). */
    onask?: (text: string) => void
    /** Enter on the slider: check the model as the answer (a scene task is open). */
    onenter?: () => void
    /** Extra line in the toolbar (the core check of the sine topic). */
    status?: Snippet
    /** Landscape phones: the model stands beside the conversation. */
    compact?: boolean
    /** The card came with a reply just now: it plays its movement once. A stored one stands still. */
    arrive?: boolean
  }

  let { topic, thread, live, at, onreopen, onattach, onask, onenter, status, compact = false, arrive = false }: Props = $props()

  const uid = $props.id()
  let wheel = $state.raw<Wheel | null>(null)

  // One wheel per card instance, rebuilt for another thread so a running motion cannot cross.
  $effect(() => {
    if (topic.id !== 'sine') return
    const w = new Wheel(thread)
    wheel = w
    return () => {
      w.destroy()
      if (wheel === w) wheel = null
    }
  })

  // The picture a stored card mounted with is not replayed; one that a reply brings is played once.
  let seenWheel: Wheel | null = null
  let seenPicture: ScenePicture | null = null
  $effect(() => {
    const w = wheel
    if (!w || topic.id !== 'sine') return
    const picture = thread.picture
    if (seenWheel !== w) {
      seenWheel = w
      seenPicture = picture
      if (!untrack(() => arrive)) return
    } else if (picture === seenPicture) return
    seenPicture = picture
    if (!live) return
    untrack(() => {
      if (picture.start !== null && picture.target !== null) w.replay()
      else if (picture.lens === 'wave') w.turn()
    })
  })

  let fold: HTMLDivElement | undefined = $state()

  /** The pressed button gives way to the model: focus goes to its slider. */
  async function reopen() {
    onreopen()
    await tick()
    await tick()
    fold?.querySelector<HTMLElement>('[data-testid="scene-slider"]')?.focus({ preventScroll: true })
  }

  // A folded card must not go on turning the model that another card shows now.
  $effect(() => {
    if (!live) untrack(() => wheel?.stop())
  })
</script>

{#snippet foot()}
  <div class="foot">
    {@render status?.()}
    <Button
      variant="quiet"
      size="sm"
      icon="table"
      aria-expanded={thread.tableOpen}
      aria-controls={thread.tableOpen ? `${uid}-table` : undefined}
      data-testid="scene-table-toggle"
      onclick={() => (thread.tableOpen = !thread.tableOpen)}
    >
      {t('lesson.plot.table')}
    </Button>
  </div>
{/snippet}

<div class="fold" class:open={live} bind:this={fold}>
  <div class="inner">
    {#if live}
      <div class="card" data-testid="scene-card" data-topic={topic.id}>
        {#if topic.id === 'sine'}
          <div class="room" class:compact>
            {#if wheel}
              <Stage talk={wheel} onask={(text) => onask?.(text)} {onattach} status={foot} {onenter} />
            {/if}
          </div>
          {#if thread.tableOpen}
            <div class="table"><SceneTable id="{uid}-table" {topic} {thread} /></div>
          {/if}
        {:else}
          <Scene {topic} {thread} lesson {compact} {status} {onattach} {onenter} />
        {/if}
      </div>
    {/if}
  </div>
</div>

{#if !live}
  <button type="button" class="reopen" data-testid="scene-reopen" onclick={() => void reopen()}>
    <Icon name={topic.id === 'sine' ? 'orbit' : 'chart-spline'} />
    {t('lesson.scene.reopen', { at: sceneLabel(topic.id, at) })}
  </button>
{/if}

<style>
  .fold {
    display: grid;
    grid-template-rows: 0fr;
    opacity: 0;
    transition:
      grid-template-rows var(--dur-panel) var(--ease-spring),
      opacity var(--dur-panel) var(--ease-spring);
  }

  .fold.open {
    grid-template-rows: 1fr;
    opacity: 1;
  }

  .inner {
    min-height: 0;
    overflow: hidden;
  }

  .card {
    min-width: 0;
  }

  /* The wheel brings its own palette through .room; the page layout around it stays the card's. */
  .card .room {
    display: block;
    height: auto;
    overflow: visible;
    background: transparent;
  }

  /* A landscape phone shows the whole wheel at once (E4): no margins of its own there. */
  .card .room.compact :global(.stage:not(.expanded)) {
    margin: 0;
  }

  .card .room.compact :global(.stage:not(.expanded) .topline) {
    padding-top: var(--space-1);
    flex-wrap: wrap;
  }

  .card .room.compact :global(.stage:not(.expanded) .switcher) {
    flex-wrap: wrap;
    margin-right: auto;
  }

  .card .room.compact :global(.stage:not(.expanded) .reading) {
    order: 1;
    margin-inline: auto;
  }

  .card .room.compact :global(.stage:not(.expanded) .canvas) {
    max-height: max(100px, 100dvh - 250px);
  }

  .card .room.compact :global(.stage:not(.expanded)) {
    max-height: max(150px, 100dvh - 128px);
    overflow-y: auto;
  }

  .foot {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-1) var(--space-3);
  }

  .foot > :global(:last-child) {
    margin-left: auto;
  }

  .table {
    margin-bottom: var(--space-4);
  }

  .reopen {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--control-h);
    padding: 0 var(--space-3);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-nav);
    font-weight: var(--weight-medium);
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      border-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out),
      transform var(--dur-fast) var(--ease-out);
  }

  .reopen :global(.icon) {
    width: var(--icon);
    height: var(--icon);
  }

  .reopen:active {
    transform: scale(0.98);
  }

  @media (hover: hover) {
    .reopen:hover {
      border-color: var(--control-border-strong);
      background: var(--hover);
      color: var(--text);
    }
  }

  @media (pointer: coarse) {
    .reopen {
      min-height: var(--hit);
      padding: 0 var(--space-4);
    }
  }
</style>

<script lang="ts">
  // One topic model outside a lesson: the Ferris wheel for the sine, the lesson's scene for the
  // other six, each on the recessed stage, with its data table and a way into the topic.
  import { content } from '../../lib/bridge/content'
  import type { Topic } from '../../lib/demo'
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Button, Icon, IconButton } from '../../lib/ui'
  import Scene from '../lesson/Scene.svelte'
  import Stage from '../lesson/studio/Stage.svelte'
  import SceneTable from '../lesson/visuals/SceneTable.svelte'
  import { Wheel } from '../lesson/visuals/wheel.svelte'
  import { labThread } from './memory'

  let { topic }: { topic: Topic } = $props()

  const uid = $props.id()
  const thread = $derived(labThread(topic))
  const wheel = $derived(topic.id === 'sine' ? new Wheel(thread) : null)

  // A turning wheel stops with its panel.
  $effect(() => {
    const w = wheel
    return () => w?.destroy()
  })

  /** The lesson of this model; every built-in topic has its thread. */
  function open() {
    const lesson = content.threads().find((x) => x.topic === topic.id)
    if (lesson) router.openThread(lesson.id)
  }
</script>

{#snippet openTopic()}
  <Button variant="ghost" size="sm" icon="square-arrow-out-up-right" data-testid="lab-open-topic" onclick={open}>{t('lab.openTopic')}</Button>
{/snippet}

<div class="model" data-testid="lab-model" data-model={topic.id}>
  {#if wheel}
    <section class="wheel" aria-labelledby="{uid}-title">
      <div class="titlebar">
        <h2 id="{uid}-title"><Icon name="orbit" /><span>{topic.sceneTitle}</span></h2>
        {@render openTopic()}
        <IconButton
          icon="table"
          label={t('lesson.scene.table')}
          pressed={thread.tableOpen}
          aria-controls={thread.tableOpen ? `${uid}-table` : undefined}
          data-testid="scene-table-toggle"
          onclick={() => (thread.tableOpen = !thread.tableOpen)}
        />
      </div>
      <div class="ground">
        <div class="room">
          <Stage talk={wheel} onask={open} asklabel={t('lab.openTopic')} />
        </div>
      </div>
      {#if thread.tableOpen}
        <div class="table"><SceneTable id="{uid}-table" {topic} {thread} /></div>
      {/if}
    </section>
  {:else}
    <Scene {topic} {thread} status={openTopic} />
  {/if}
</div>

<style>
  .wheel {
    overflow: hidden;
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
  }

  .titlebar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 var(--space-3);
    min-height: 48px;
    padding: var(--space-1) var(--space-2) var(--space-1) var(--space-4);
    border-bottom: var(--border) solid var(--line);
  }

  h2 {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    color: var(--text-strong);
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
    overflow-wrap: anywhere;
  }

  h2 :global(.icon) {
    flex: none;
    width: var(--icon);
    height: var(--icon);
    color: var(--plot);
  }

  .ground {
    padding: var(--space-4);
    background: var(--bg-stage);
  }

  /* The wheel brings its own palette through .room; the layout around it stays the lab's. */
  .ground .room {
    display: block;
    height: auto;
    overflow: visible;
    background: transparent;
  }

  .room :global(.stage:not(.expanded)) {
    margin: 0;
  }

  .table {
    padding: var(--space-3) var(--space-4) var(--space-4);
    border-top: var(--border) solid var(--line);
  }

  /* The lesson's scene, restyled for the lab: the same title line and a much taller stage. */
  .model :global(.scene .bar) {
    min-height: 48px;
  }

  .model :global(.scene .title) {
    color: var(--text-strong);
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
  }

  .model :global(.scene .title .truncate) {
    white-space: normal;
    overflow-wrap: anywhere;
    text-wrap: balance;
  }

  .model :global(.scene .stage) {
    height: clamp(300px, 100dvh - 440px, 520px);
    background: var(--bg-stage);
  }

  /* A circle scene stops growing at a radius of 124 px: more height would only be empty. */
  .model :global(.scene.circle .stage) {
    height: 320px;
  }

  /* The live numbers have a line of their own, so a longer value never resizes the slider. */
  .model :global(.scene .controls) {
    grid-template-columns: auto minmax(0, 1fr);
    row-gap: 0;
    padding-right: var(--space-4);
  }

  .model :global(.scene .readout) {
    order: -1;
    grid-column: 1 / -1;
    flex-wrap: wrap;
    justify-content: center;
    padding: var(--space-2) 0 0 var(--space-2);
    font-size: var(--text-lead);
    font-weight: var(--weight-semibold);
  }

  @media (max-width: 649px) {
    .ground {
      padding: 0;
    }

    .room :global(.stage:not(.expanded)) {
      border-width: 0;
      border-radius: 0;
    }

    .model :global(.scene .stage) {
      height: clamp(260px, 44dvh, 400px);
    }

    /* On a phone the circle and its wave are limited by the width. */
    .model :global(.scene.circle .stage) {
      height: clamp(170px, 34vw + 44px, 260px);
    }
  }

  /* "Open topic" stays in the title line where it fits; the title wraps instead of the bar. */
  @media (min-width: 360px) and (max-width: 649px) {
    .model :global(.scene .bar) {
      column-gap: var(--space-1);
    }

    .model :global(.scene .title) {
      flex-basis: 120px;
    }

    .model :global(.scene .status) {
      order: 0;
      flex-basis: auto;
      padding: 0;
    }

    .model :global(.scene .tools) {
      margin-left: auto;
    }
  }

  /* Landscape phone: model and slider within one short screen. */
  @media (max-height: 480px) {
    .titlebar,
    .model :global(.scene .bar) {
      min-height: 44px;
    }

    .ground {
      padding: 0;
    }

    /* The wheel's height follows its width: narrow the picture until the slider fits under it. */
    .room :global(.stage:not(.expanded) .art) {
      max-width: calc((100dvh - var(--header-h) - 168px) * 1.627);
    }

    .model :global(.scene .stage),
    .model :global(.scene.circle .stage) {
      height: max(130px, 100dvh - var(--header-h) - 160px);
    }

    .model :global(.scene .readout) {
      padding-top: var(--space-1);
      font-size: var(--text-small);
    }
  }
</style>

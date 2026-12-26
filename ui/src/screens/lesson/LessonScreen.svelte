<script lang="ts">
  // One screen for every topic (docs/mvp-v2/DESIGN_SYSTEM.md 4.2): the learner's own and the
  // built-in ones are the same conversation up to 820 px wide. A built-in topic opens with its
  // question, a short explanation, its interactive model and the core's tasks; then the chat goes
  // on, with the connected model or, without one, with the offline script. The composer is a
  // footer outside the scrolling feed, so it never covers the text (C5). On landscape phones the
  // model stands beside the conversation (E4).
  //
  // Parts: PracticeArea (the topic's lesson), ConversationList and ConversationExtras (the chat),
  // ComposerArea (the footer), SidePanel (notes, attempts). State: lesson-page.svelte.ts and
  // lesson-talk.svelte.ts.
  import { onMount } from 'svelte'
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Empty, PageHeading } from '../../lib/ui'
  import { isMod } from '../../lib/ui/platform'
  import { useHeaderActions, useHeaderReplace } from '../../shell/header-actions.svelte'
  import FindPanel from './FindPanel.svelte'
  import LessonHeader from './LessonHeader.svelte'
  import ComposerArea from './ComposerArea.svelte'
  import ConversationExtras from './ConversationExtras.svelte'
  import ConversationList from './ConversationList.svelte'
  import { LessonPage } from './lesson-page.svelte'
  import LessonScene from './LessonScene.svelte'
  import PracticeArea from './PracticeArea.svelte'
  import SidePanel from './SidePanel.svelte'

  const page = new LessonPage()
  onMount(() => void page.sample.compute())

  const talk = page.talk
  const thread = $derived(page.thread)
  const topic = $derived(page.topic)

  function hasModal(): boolean {
    return router.settings !== null || !!document.querySelector('dialog[open], [aria-modal="true"]')
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.defaultPrevented || e.isComposing) return
    const key = e.code.startsWith('Key') ? e.code.slice(3).toLowerCase() : e.key.toLowerCase()
    if (isMod(e) && !e.altKey && !e.shiftKey && key === 'f') {
      if (hasModal() || !page.thread?.messages.length) return
      e.preventDefault()
      if (!e.repeat) page.find.openPanel()
      return
    }
    if (e.key !== 'Escape' || e.repeat) return
    if (hasModal()) return
    if (page.find.open) {
      e.preventDefault()
      page.find.close(true)
      return
    }
    if (talk.phase === 'idle' || page.notesOpen || page.attemptsOpen) return
    e.preventDefault()
    talk.stop()
  }

  useHeaderActions(headerActions)
  useHeaderReplace(findBar, () => page.find.open)
</script>

<svelte:window {onkeydown} />

{#snippet headerActions()}
  <LessonHeader {page} />
{/snippet}

{#snippet findBar()}
  <FindPanel {page} />
{/snippet}

<div class="lesson" class:landscape={!!topic && page.landscape.current} data-testid="lesson" data-topic={topic?.id ?? 'own'}>
  <PageHeading text={page.title} hidden />

  <div class="feed" bind:this={page.feed} onscroll={page.onscroll} inert={page.notesOpen && page.narrow.current} data-testid="lesson-feed">
    <div class="col" data-flip bind:this={page.column}>
      {#if topic && thread && page.landscape.current}
        <div class="side" data-testid="lesson-side"><LessonScene {page} /></div>
      {/if}
      {#if thread}
        <div class="talk" data-testid={page.own ? 'own-topic' : undefined}>
          <PracticeArea {page} {thread} />
          <ConversationList {page} {thread} />
          <ConversationExtras {page} />
        </div>
      {:else}
        <Empty title={t('lesson.missing.title')} line={t('lesson.missing.line')} />
      {/if}
    </div>
  </div>

  <ComposerArea {page} />

  <SidePanel {page} />
</div>

<style>
  /* The notes panel waits outside the right edge. */
  .lesson {
    position: relative;
    overflow: clip;
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .feed {
    flex: 1;
    min-height: 0;
    overflow-x: clip;
    overflow-y: auto;
    overflow-anchor: none;
    overscroll-behavior: contain;
    scrollbar-width: thin;
    /* Focused or revealed items keep a gap to the composer below. */
    scroll-padding-block: var(--space-4);
  }

  .col {
    width: min(var(--content-max), 100% - 2 * var(--page-gutter));
    margin: 0 auto;
  }

  .feed .col {
    padding: var(--space-4) 0 var(--space-6);
  }

  .talk {
    min-width: 0;
    overflow-wrap: anywhere;
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }

  @media (max-width: 649px) {
    .feed .col {
      padding: var(--space-5) 0 var(--space-6);
    }
  }

  /* Landscape phone: scene on the left, sticky; the conversation scrolls on the right (E4). */
  .landscape .feed .col {
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
    align-items: start;
    gap: var(--space-4);
    padding: var(--space-2) 0 var(--space-4);
  }

  .side {
    position: sticky;
    top: var(--space-2);
  }

  /* The expanded lab covers the window, the composer included. */
  .side:has(:global(.stage.expanded)) {
    z-index: 90;
  }

  .landscape .talk {
    gap: var(--space-4);
  }
</style>

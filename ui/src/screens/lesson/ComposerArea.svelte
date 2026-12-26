<script lang="ts">
  // The footer of the lesson: the composer and one status line. It stands outside the scrolling
  // feed, so it never covers the text (C5).
  import { tutor } from '../../lib/data/tutor.svelte'
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import Composer from './Composer.svelte'
  import JumpToLatest from './JumpToLatest.svelte'
  import type { LessonPage } from './lesson-page.svelte'
  import { selectionQuote } from './selection'

  let { page }: { page: LessonPage } = $props()

  const thread = $derived(page.thread)
  const talk = $derived(page.talk)

  // Room for the button beside the column: its touch size and a gap on both sides.
  const BESIDE_PX = 68
  let footerWidth = $state(0)
  let colWidth = $state(0)
  const beside = $derived((footerWidth - colWidth) / 2 >= BESIDE_PX)
  const jump = $derived(!page.scroll.pinned && page.scroll.more && !!thread?.messages.length)

  // A1: selected text inside a tutor reply shows a button in the composer tool row once the
  // pointer is released (or right away for keyboard selection).
  let quote = $state('')
  let pointerDown = false

  function refreshQuote() {
    if (!page.canQuote) {
      quote = ''
      return
    }
    const next = selectionQuote(page.feed)
    if (next) {
      quote = next
    } else if (!document.activeElement?.matches('[data-testid="composer-quote"]')) {
      quote = ''
    }
  }

  $effect(() => {
    void thread?.id
    if (!page.canQuote) quote = ''
    else quote = ''
  })

  function onquote() {
    const text = quote
    if (!text) return
    quote = ''
    window.getSelection()?.removeAllRanges()
    page.attachExcerpt({ kind: 'excerpt', label: t('lesson.composer.fromTutor'), text })
  }
</script>

<svelte:document
  onpointerdown={() => (pointerDown = true)}
  onpointerup={() => {
    pointerDown = false
    refreshQuote()
  }}
  onpointercancel={() => {
    pointerDown = false
    refreshQuote()
  }}
  onselectionchange={() => {
    if (!pointerDown) refreshQuote()
  }}
  onfocusout={() => {
    if (quote && !pointerDown) queueMicrotask(refreshQuote)
  }}
/>

<div class="footer" bind:offsetHeight={page.footerHeight} bind:clientWidth={footerWidth} inert={page.notesOpen && page.narrow.current} data-testid="lesson-footer">
  <div class="col" data-flip bind:clientWidth={colWidth}>
    <div class="jump" class:beside class:shown={jump}><JumpToLatest visible={jump} onclick={() => page.scroll.toEnd({ smooth: true })} /></div>
    {#if thread}
      <Composer
        bind:this={page.composer}
        bind:input={page.composerInput}
        {thread}
        phase={talk.phase}
        stopping={talk.flow.stopping}
        scene={!!page.topic}
        quote={page.canQuote ? quote : ''}
        {onquote}
        onsend={talk.send}
        ontyping={talk.typing}
        onstop={talk.stop}
        onattach={page.attach}
        onmodels={() => router.go('settings', 'models')}
        onmode={page.setMode}
      />
    {/if}
    <p class="status-line" class:sr-only={!!tutor.active && !page.planProgress}>
      <span data-testid="tutor-status">{page.statusLine}</span>
      {#if page.planProgress}
        <span class="progress" data-testid="plan-progress">{t('lesson.status.progress', page.planProgress)}</span>
      {/if}
    </p>
  </div>
</div>

<style>
  .footer {
    position: relative;
    flex: none;
    padding: 0 0 var(--space-2);
    background: var(--bg);
  }

  .col {
    width: min(var(--content-max), 100% - 2 * var(--page-gutter));
    margin: 0 auto;
  }

  /* Beside the end of the feed, above the composer; it takes no height of its own. */
  .jump {
    position: relative;
    height: 0;
  }

  .jump.beside :global(.jump-latest) {
    right: -56px;
    left: auto;
  }

  /* A narrow page has no room beside the text: the text fades out under the button. */
  .jump:not(.beside)::before {
    position: absolute;
    right: 0;
    bottom: 0;
    left: 0;
    height: 88px;
    background: linear-gradient(to top, var(--bg) 60%, transparent);
    opacity: 0;
    pointer-events: none;
    transition: opacity var(--fade-base) var(--ease-out);
    content: '';
  }

  .jump.shown:not(.beside)::before {
    opacity: 1;
  }

  /* Neither line is cut: what does not fit beside the other goes under it. */
  .status-line {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 2px var(--space-4);
    padding: var(--space-2) var(--space-3) 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .status-line span {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  @media (max-width: 380px) {
    .status-line { padding-inline: 0; }
  }

  /* Short screens: the status line gives its height to the conversation. */
  @media (max-height: 600px) {
    .status-line {
      display: none;
    }

    .footer {
      padding-bottom: var(--space-1);
    }
  }
</style>

<script lang="ts">
  // Start (docs/mvp-v2/DESIGN_SYSTEM.md 4.1): one question in a large field. Enter opens a new
  // topic under "My topics" with the question waiting in it (`pendingInitialPrompt`); the words of
  // a built-in topic's own title open that topic. Below: a card to connect a model while none is
  // connected, the interactive topics, and one line back to the last topic.
  import { content } from '../../lib/bridge/content'
  import type { StartMode } from '../../lib/data/initial-prompt'
  import type { TopicId } from '../../lib/demo'
  import { demoStorage } from '../../lib/demo/storage'
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Icon } from '../../lib/ui'
  import AskField from './AskField.svelte'
  import ConnectModel from './ConnectModel.svelte'
  import { lastThread, resumeOf, threadOf } from './model'
  import Showcase from './Showcase.svelte'

  const headingId = $props.id()

  let request = $state('')
  let mode: StartMode = $state(demoStorage.get('startMode') === 'guided' ? 'guided' : 'explain')
  let input: HTMLTextAreaElement | undefined = $state()

  const resume = $derived(resumeOf(lastThread()?.id ?? ''))

  // Opening the screen puts the caret in the field (keyboard and mouse). On touch screens the
  // keyboard would cover the page, so the page heading takes focus instead, as on every other
  // route (B4).
  let freshHandled = router.freshToken
  $effect(() => {
    // New topic while already here: start from an empty field.
    if (router.freshToken !== freshHandled) {
      freshHandled = router.freshToken
      request = ''
    }
    const token = router.focusToken
    const moved = token !== router.focusHandled
    router.focusHandled = token
    if (!window.matchMedia('(pointer: coarse)').matches) input?.focus({ preventScroll: true })
    else if (moved) document.getElementById(headingId)?.focus({ preventScroll: true })
  })

  function onopen(topic: TopicId) {
    const th = threadOf(topic)
    if (th) router.openThread(th.id)
  }

  function onmode(next: StartMode) {
    mode = next
    demoStorage.set('startMode', next)
  }

  let opening = false

  async function submit() {
    const text = request.trim()
    if (!text || opening) return
    const builtin = content.topics().find((tp) => tp.title.toLowerCase() === text.toLowerCase())
    if (builtin) return onopen(builtin.id)
    // The topic is stored first: after a refusal (shown) the question is still in the field.
    opening = true
    const own = await content.startTopic({ text, mode })
    opening = false
    if (own && router.area === 'start') router.openThread(own.id)
  }
</script>

<div class="start" data-testid="start">
  <div class="col" data-flip>
    <h1 id={headingId} tabindex="-1" data-page-heading>{t('lesson.start.heading')}</h1>
    <AskField bind:value={request} bind:input {mode} {onmode} labelledby={headingId} onsubmit={() => void submit()} />

    <ConnectModel />

    <Showcase {onopen} />

    {#if resume}
      <button type="button" class="resume" data-testid="start-resume" onclick={() => resume.open()}>
        <Icon name="history" />
        <span class="resume-text">
          {t('lesson.start.resumeShort')}
          <strong>{resume.title}</strong>
        </span>
        <span class="resume-meta">
          {resume.state}{#if resume.when} · <time datetime={resume.datetime}>{resume.when}</time>{/if}
        </span>
        <Icon name="arrow-right" class="go" />
      </button>
    {/if}
  </div>
</div>

<style>
  .start {
    min-height: 100%;
  }

  .col {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    width: min(var(--start-max), 100% - 2 * var(--page-gutter));
    margin: 0 auto;
    padding: clamp(28px, 15vh, 152px) 0 var(--space-12);
  }

  h1 {
    color: var(--text-strong);
    font-size: clamp(26px, 4vw, 34px);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-tight);
    letter-spacing: var(--tracking-heading);
    text-align: center;
    text-wrap: balance;
  }

  .resume {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 44px;
    padding: 0 var(--space-3);
    border: 0;
    border-radius: var(--radius-lg);
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-small);
    text-align: left;
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }

  .resume :global(.icon) {
    flex: none;
    width: var(--icon);
    height: var(--icon);
  }

  .resume-text {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .resume-text strong {
    color: var(--text);
    font-weight: var(--weight-medium);
  }

  .resume-meta {
    flex: none;
    margin-left: auto;
    font-size: var(--text-meta);
  }

  @media (max-width: 649px) {
    .col {
      gap: var(--space-5);
      padding-top: clamp(24px, 7vh, 64px);
    }

    .resume-meta {
      display: none;
    }

    .resume :global(.go) {
      margin-left: auto;
    }
  }

  @media (hover: hover) {
    .resume:hover {
      background: var(--hover);
      color: var(--text);
    }
  }
</style>

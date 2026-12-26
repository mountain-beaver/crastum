<script module lang="ts">
  import { tutor } from '../../lib/data/tutor.svelte'
  import { RedrawFlow } from './visuals/redraw.svelte'

  // Kept for the window so a redraw finishes and updates its thread even after switching topics.
  const redrawFlow = new RedrawFlow({
    port: () => tutor.port,
  })
</script>

<script lang="ts">
  // The conversation of the topic: messages and replies in order, the check under its message,
  // the question that waits for a model, and the card that connects one.
  import { data } from '../../lib/data/app.svelte'
  import { limitReset, subscriptions } from '../../lib/data/subscriptions.svelte'
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Button, IconButton } from '../../lib/ui'
  import ConnectModel from '../start/ConnectModel.svelte'
  import ChatError from './ChatError.svelte'
  import { rateLimitProvider } from './chat-errors'
  import ChatReply from './ChatReply.svelte'
  import LearnerBubble from './LearnerBubble.svelte'
  import QueuedBubble from './QueuedBubble.svelte'
  import type { LessonPage } from './lesson-page.svelte'
  import { questionsOf } from './portions.svelte'
  import LessonScene from './LessonScene.svelte'
  import MicroCheckCard from './MicroCheckCard.svelte'
  import type { ChatMessage, ChatTurn, LessonThread } from './state.svelte'
  import TutorMessage from './TutorMessage.svelte'
  import type { SceneBlock } from './visuals/scene'

  interface Props {
    page: LessonPage
    thread: LessonThread
  }

  let { page, thread }: Props = $props()

  const talk = $derived(page.talk)
  function suggest(text: string) {
    page.focusDraft()
    void talk.ask(text, null)
  }

  const prompts = ['example', 'draw', 'simpler'] as const
  const flow = $derived(talk.flow)
  const topic = $derived(page.topic)
  const own = $derived(page.own)
  const waiting = $derived(talk.waiting)
  const lastMessage = $derived(talk.lastMessage)
  const questions = $derived(questionsOf(thread.messages))
  /** Older messages that are not on the page yet. */
  const left = $derived(page.portions.left(thread))
</script>

{#snippet sceneCard(block: SceneBlock, at: string)}
  <LessonScene {page} {block} {at} />
{/snippet}

{#snippet problem(question: ChatMessage | undefined, code: string, partial: boolean, proxyIgnored = false, chat?: ChatTurn)}
  {@const limitKind = code === 'cli_rate_limited' ? rateLimitProvider(chat, tutor.config?.providers) : null}
  {@const resetAt = limitKind ? limitReset(subscriptions.of(limitKind)?.limits ?? [], data.now) : null}
  <ChatError
    {code}
    {partial}
    {proxyIgnored}
    {limitKind}
    {resetAt}
    command={talk.signIn}
    canSwitch={talk.canSwitch}
    canOffline={!!topic}
    disabled={talk.phase !== 'idle'}
    onretry={() => question && void talk.retry(question)}
    onswitch={() => page.composer?.openModels()}
    onmodels={() => router.go('settings', 'models')}
    onskills={() => router.go('skills')}
    onguided={() => page.setMode('guided')}
    onfinish={() => page.finish(code)}
    onoffline={() => question && talk.offlineInstead(question)}
  />
{/snippet}

{#snippet check()}
  <IconButton icon="clipboard-check" label={t('lesson.check.start')} disabled={!talk.canCheck || talk.checking} data-testid="message-check" onclick={talk.checkUnderstanding} />
{/snippet}

{#snippet explain()}
  <button type="button" class="suggestion" data-testid="just-explain" onclick={talk.justExplain}>{t('lesson.chat.justExplain')}</button>
{/snippet}

{#snippet suggestions()}
  <div class="suggestions">
    {#if !talk.waits}
      <button type="button" class="suggestion" onclick={talk.justExplain}>{t('lesson.chat.justExplain')}</button>
    {/if}
    {#each prompts as key (key)}
      {@const label = t(`lesson.chat.${key}`)}
      <button type="button" class="suggestion" onclick={() => suggest(label)}>{label}</button>
    {/each}
  </div>
{/snippet}

{#snippet practiceCard()}
  <!-- Solo turns help off; the check waits until the topic leaves it. -->
  {#if thread.practice && thread.practice.phase !== 'idle' && !thread.solo}
    <MicroCheckCard
      flow={thread.practice}
      onconnect={() => router.go('settings', 'models')}
      onreview={() => router.go('practice', 'review')}
      oncontinue={page.focusDraft}
      onask={page.canAskTask ? page.attachExcerpt : undefined}
      onsave={(text) => page.saveToNotes(thread, text)}
    />
  {/if}
{/snippet}

<!-- Streaming text is not read out piece by piece; the line below says when it is complete. -->
<div class="log" role="log" aria-live="off" aria-busy={left > 0} aria-label={t('lesson.log')} data-testid="lesson-log">
  {#each left ? thread.messages.slice(left) : thread.messages as m (m.id)}
    {#if m.role === 'learner'}
      <LearnerBubble id={m.id} text={m.text} attachment={m.attachment} testid="sent-message" />
    {:else if m.reply}
      <TutorMessage id={m.id} reply={m.reply} web={data.host === 'web'} />
    {:else}
      {@const question = questions.get(m.id)}
      {#snippet failure()}{@render problem(question, m.chat?.code ?? 'internal', !!m.text.trim(), !!m.chat?.proxyIgnored, m.chat)}{/snippet}
      <ChatReply
        message={m}
        {thread}
        redraw={redrawFlow}
        canRedraw={data.host === 'native' && !!tutor.active}
        waiting={flow.stopping ? t('lesson.chat.stopping') : t('lesson.chat.thinking')}
        onsave={(text) => page.saveToNotes(thread, text)}
        scene={sceneCard}
        repeat={m === lastMessage && question && tutor.active && !thread.solo ? () => void talk.ask(question.text, question.attachment ?? null, undefined, question.mode) : undefined}
        suggestions={m === lastMessage && tutor.active && !thread.solo && !talk.checking ? suggestions : undefined}
        failure={m === lastMessage ? failure : undefined}
        explain={m === lastMessage && talk.waits ? explain : undefined}
        check={m === lastMessage && data.host === 'native' && !thread.solo && !talk.waits ? check : undefined}
      />
    {/if}
    {#if thread.practice?.after === m.id}{@render practiceCard()}{/if}
  {/each}
  <!-- Its message is gone (a retry replaces a failed reply): the check goes on at the end. -->
  {#if !thread.messages.some((m) => m.id === thread.practice?.after)}{@render practiceCard()}{/if}

  {#if thread.queued}
    <QueuedBubble text={thread.queued.text} attachment={thread.queued.attachment} onback={talk.takeBack} />
  {/if}

  {#if waiting}
    <LearnerBubble text={waiting} testid="learner-message" />
  {:else if lastMessage?.role === 'learner' && talk.phase === 'idle' && (topic || tutor.active)}
    <!-- Atlas closed, or the topic was left, before the answer came. -->
    {@render problem(lastMessage, 'unanswered', false)}
  {/if}

  {#if own && (waiting || lastMessage?.role === 'learner')}
    {#if data.host === 'web'}
      <p class="note" data-testid="connect-web">{t('lesson.connect.web')}</p>
    {:else}
      <!-- Hides itself once a model is connected and signed in. -->
      <ConnectModel topic onconnected={() => (waiting ? void talk.askWaiting() : lastMessage?.role === 'learner' && void talk.retry(lastMessage))} />
      {#if talk.noModel && tutor.config?.providers.length}
        <!-- Providers exist but none answers now (the active one was removed). -->
        <p class="note">{t('lesson.connect.title')}</p>
        <div><Button data-testid="connect-choose" onclick={() => page.composer?.openModels()}>{t('lesson.error.switch')}</Button></div>
      {/if}
    {/if}
  {/if}
  {#if waiting && tutor.active && talk.phase === 'idle' && tutor.statusOf() !== 'signIn'}
    <div>
      <Button variant="primary" icon="send" data-testid="own-ask" onclick={() => void talk.askWaiting()}>{t('lesson.chat.answer')}</Button>
    </div>
  {/if}
</div>
<p class="sr-only" role="status">{#key talk.announced}{talk.announced ? t('lesson.chat.newAnswer') : ''}{/key}</p>

<style>
  .suggestions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-inline-start: var(--space-2);
  }

  .suggestion {
    padding: 5px 11px;
    min-height: var(--hit);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-meta);
    cursor: pointer;
    transition: background-color var(--dur-fast) var(--ease-out), color var(--dur-fast) var(--ease-out);
  }

  @media (hover: hover) {
    .suggestion:hover {
      background: var(--hover);
      color: var(--text);
    }
  }

  .log {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }

  .log:empty {
    display: none;
  }

  .note {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  @media (max-width: 649px) {
    .suggestions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-inline-start: var(--space-2);
  }

  .suggestion {
    padding: 5px 11px;
    min-height: var(--hit);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-meta);
    cursor: pointer;
    transition: background-color var(--dur-fast) var(--ease-out), color var(--dur-fast) var(--ease-out);
  }

  @media (hover: hover) {
    .suggestion:hover {
      background: var(--hover);
      color: var(--text);
    }
  }

  .log {
      gap: var(--space-5);
    }
  }

  /* Landscape phone: the conversation beside the model (LessonScreen.svelte). */
  :global(.lesson.landscape) .log {
    gap: var(--space-4);
  }
</style>

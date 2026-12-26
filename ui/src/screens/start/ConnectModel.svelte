<script module lang="ts">
  import { tutor } from '../../lib/data/tutor.svelte'
  import { ConnectFlow, type Offer } from './connect.svelte'

  // One flow for the window: leaving Start while a connection is tested and coming back shows
  // that connection, and never starts a second one.
  const flow = new ConnectFlow(
    () => tutor.port,
    async () => {
      await tutor.refreshConfig()
      return tutor.config
    },
    (id, code) => tutor.noteTest(id, code),
  )
</script>

<script lang="ts">
  // "Connect an AI model" on Start and in an unanswered topic (contract: T5): a plain block of text
  // and buttons, no card. On the desktop host, while no provider
  // is configured, it looks for local CLIs and Ollama once and connects the chosen one with one
  // click (Claude Code and Codex connect themselves once they are signed in); sign-in and failures stay in place, and on Start it can be dismissed for good.
  import { tick, untrack } from 'svelte'
  import type { ProviderKind } from '../../lib/bridge/tutor'
  import { data } from '../../lib/data/app.svelte'
  import { auto } from '../../lib/data/auto-connect.svelte'
  import { modelName } from '../../lib/data/model-name'
  import { kindName, reasonLine } from '../../lib/data/tutor-text'
  import { demoStorage } from '../../lib/demo/storage'
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Button, IconButton, NativeSelect, toast } from '../../lib/ui'

  interface Props {
    /** Inside a topic: it is part of an unanswered question, so it cannot be dismissed. */
    topic?: boolean
    onconnected?: () => void
  }

  let { topic = false, onconnected }: Props = $props()
  const headingId = $props.id()

  let dismissed = $state(demoStorage.get('connectDismissed') === '1')
  let card: HTMLElement | undefined = $state()
  const choice: Partial<Record<ProviderKind, string>> = $state({})

  flow.reopen()

  const providers = $derived(tutor.config?.providers ?? [])
  const connection = $derived(flow.connection)
  const unfinished = $derived(
    connection.state === 'connecting' || connection.state === 'signIn' || connection.state === 'error',
  )
  const show = $derived(
    data.host === 'native' &&
      tutor.ready &&
      tutor.config !== null &&
      (topic || !dismissed) &&
      (providers.length === 0 || unfinished),
  )

  // Claude Code, Codex and OpenCode connect themselves (D-130, D-131): what is left for the learner is a sign-in,
  // or a program that was removed before. Until the first look is over nothing is offered.
  const waiting = $derived(connection.state === 'idle' ? auto.programs.filter((p) => p.code === 'cli_not_authenticated' && !p.off) : [])
  const commandOf = (kind: ProviderKind) => tutor.config?.kinds.find((k) => k.kind === kind)?.sign_in ?? ''
  const offers = $derived(
    flow.detection.state === 'found' && auto.looked ? flow.detection.offers.filter((o) => !waiting.some((p) => p.kind === o.kind)) : [],
  )
  let checking = $state(false)
  async function lookAgain() {
    checking = true
    await auto.look()
    await tick()
    checking = false
  }
  // Connected by itself while the card was in view. Only after a press here the kept question goes
  // out: a program that signs in elsewhere sends nothing of the learner's.
  let empty = untrack(() => providers.length === 0)
  $effect.pre(() => {
    const none = providers.length === 0
    if (empty && !none && untrack(() => flow.connection.state === 'idle')) {
      leaveCard()
      if (checking && onconnected) queueMicrotask(onconnected)
    }
    empty = none
  })
  const ollama = $derived(offers.find((o) => o.kind === 'ollama'))
  const locked = $derived(connection.state === 'connecting' || connection.state === 'signIn')

  const stateText = $derived.by(() => {
    const c = flow.connection
    if (c.state === 'connecting') return t('lesson.start.connect.connecting', { name: kindName(c.kind) })
    if (c.state === 'signIn') return t('lesson.start.connect.signIn', { name: kindName(c.kind) })
    if (c.state === 'error') return reasonLine(c.code)
    const d = flow.detection
    if (!auto.looked || checking) return t('lesson.start.connect.looking')
    if (waiting.length) return t('lesson.start.connect.signIn', { name: kindName(waiting[0].kind) })
    if (d.state === 'none') return t('lesson.start.connect.none')
    if (d.state === 'failed') return t('lesson.start.connect.failed')
    if (d.state === 'found') return t('lesson.start.connect.found')
    return t('lesson.start.connect.looking')
  })

  // Detection runs once when the card first shows, and never in the web demo or with a provider.
  let detected = false
  $effect(() => {
    if (!show || detected || providers.length > 0) return
    detected = true
    void flow.detect()
  })

  // Before the DOM drops the card, remember whether focus was inside and report the success.
  let reported = false
  $effect.pre(() => {
    const c = flow.connection
    if (c.state !== 'done' || reported) return
    reported = true
    toast.show(t('lesson.start.connect.connected', { name: c.label }))
    leaveCard()
    // The config is read again before the connection counts as done, so a model answers now.
    if (onconnected) queueMicrotask(onconnected)
  })

  /** The card goes away: focus inside it moves to the question, on touch to the heading (no keyboard). */
  function leaveCard() {
    if (!card?.contains(document.activeElement)) return
    const target = window.matchMedia('(pointer: coarse)').matches ? 'h1[data-page-heading]' : (topic ? '[data-testid="composer-input"]' : '[data-testid="start-input"]')
    document.querySelector<HTMLElement>(`#main ${target}`)?.focus({ preventScroll: true })
  }

  function dismiss() {
    leaveCard()
    dismissed = true
    demoStorage.set('connectDismissed', '1')
    flow.dispose()
  }

  /** The model picked for an offer, or its first one. */
  function modelOf(o: Offer): string | undefined {
    const chosen = choice[o.kind]
    return chosen && o.models.includes(chosen) ? chosen : o.models[0]
  }

  function connectOffer(o: Offer) {
    void flow.connect(o, modelOf(o))
  }
</script>

{#if show}
  <div class="connect" data-testid="connect-card" role="region" aria-labelledby={headingId} bind:this={card}>
    <div class="head">
      <h2 id={headingId}>{t(topic ? 'lesson.connect.title' : 'lesson.start.connect.title')}</h2>
      {#if !topic}
        <IconButton icon="x" size="sm" label={t('lesson.start.connect.dismiss')} onclick={dismiss} data-testid="connect-dismiss" />
      {/if}
    </div>
    {#if topic}<p class="state">{t('lesson.connect.line')}</p>{/if}

    <p class="state" class:bad={connection.state === 'error'} role="status">{stateText}</p>

    {#if connection.state === 'signIn'}
      <div class="signin">
        <div class="command" role="group" aria-label={t('lesson.start.connect.command')}>
          <code class="cmd">{connection.command}</code>
        </div>
        <Button size="sm" onclick={() => void flow.recheck()}>{t('lesson.start.connect.recheck')}</Button>
      </div>
    {/if}

    {#if auto.looked && waiting.length}
      <div class="signin" data-testid="connect-sign-in">
        <div class="command" role="group" aria-label={t('lesson.start.connect.command')}>
          <code class="cmd">{commandOf(waiting[0].kind)}</code>
        </div>
        <Button size="sm" disabled={checking} onclick={() => void lookAgain()}>{t('lesson.start.connect.recheck')}</Button>
      </div>
    {/if}

    <div class="row">
      {#each offers as o (o.kind)}
        <Button
          size="sm"
          data-testid="connect-offer"
          data-kind={o.kind}
          disabled={locked || (o.kind === 'ollama' && o.models.length === 0)}
          onclick={() => connectOffer(o)}
        >
          {t('lesson.start.connect.connect', { name: kindName(o.kind) })}
        </Button>
        {#if o.models.length > 1}
          <label class="field">
            <span>{t(o.kind === 'ollama' ? 'lesson.start.connect.ollamaModel' : 'settings.detected.ollamaModel')}</span>
            <NativeSelect value={modelOf(o) ?? ''} onchange={(m) => (choice[o.kind] = m)} options={o.models.map((m) => ({ value: m, label: modelName(m) }))} />
          </label>
        {/if}
      {/each}
      <Button variant="ghost" size="sm" data-testid="connect-key" onclick={() => router.go('settings', 'models')}>
        {t('lesson.start.connect.key')}
      </Button>
    </div>

    {#if ollama && ollama.models.length === 0}
      <div class="note">
        <span>{t('lesson.start.connect.noOllamaModels')}</span>
        <Button size="sm" onclick={() => void flow.detect()}>{t('lesson.start.connect.recheck')}</Button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .connect {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-2);
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  /* The close button follows the title and adds no height to its line. */
  .head :global(button) {
    flex: none;
    margin-block: -8px;
  }

  h2 {
    margin: 0;
    color: var(--text-strong);
    font-size: var(--text-lead);
    font-weight: var(--weight-medium);
    line-height: var(--leading-tight);
  }

  .state {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: var(--leading-body);
  }

  .state.bad {
    color: var(--danger);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-4);
  }

  /* The quiet button has no edge: its words keep the left edge of the block, on a line of its own too. */
  .row > :global([data-testid='connect-key']) {
    margin-inline-start: -10px;
  }

  .field {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-width: 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .field :global(select) {
    min-height: var(--control-h-sm);
    max-width: 100%;
    padding: 0 var(--space-2);
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--text);
    font-size: var(--text-meta);
    transition: border-color var(--dur-fast) var(--ease-out);
  }

  .field :global(select:focus-visible) {
    outline: var(--focus-width) solid var(--focus-ring);
    outline-offset: var(--focus-offset);
  }

  .signin {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-2);
  }

  .command {
    max-width: 100%;
  }

  .cmd {
    display: block;
    max-width: 100%;
    padding: var(--space-2) var(--space-3);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text-strong);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
    overflow-x: auto;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .note {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: var(--leading-body);
  }

  @media (pointer: coarse) {
    .field :global(select) {
      min-height: var(--hit);
    }
  }
</style>

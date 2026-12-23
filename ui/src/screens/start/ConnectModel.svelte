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
  // The card "Connect an AI model" on Start (contract: T5). On the desktop host, while no provider
  // is configured, it looks for local CLIs and Ollama once and connects the chosen one with one
  // click; sign-in and failures stay in the card, which can be dismissed for good.
  import { data } from '../../lib/data/app.svelte'
  import { kindName, reasonLine } from '../../lib/data/tutor-text'
  import { demoStorage } from '../../lib/demo/storage'
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Button, IconButton, toast } from '../../lib/ui'

  interface Props {
    /** Inside a topic: it is part of an unanswered question, so it cannot be dismissed. */
    topic?: boolean
    onconnected?: () => void
  }

  let { topic = false, onconnected }: Props = $props()
  const headingId = $props.id()

  let dismissed = $state(demoStorage.get('connectDismissed') === '1')
  let card: HTMLElement | undefined = $state()
  let ollamaChoice = $state('')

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

  const offers = $derived(flow.detection.state === 'found' ? flow.detection.offers : [])
  const ollama = $derived(offers.find((o) => o.kind === 'ollama'))
  const ollamaModels = $derived(ollama?.models ?? [])
  const ollamaModel = $derived(ollamaModels.includes(ollamaChoice) ? ollamaChoice : (ollamaModels[0] ?? ''))
  const locked = $derived(connection.state === 'connecting' || connection.state === 'signIn')

  const stateText = $derived.by(() => {
    const c = flow.connection
    if (c.state === 'connecting') return t('lesson.start.connect.connecting', { name: kindName(c.kind) })
    if (c.state === 'signIn') return t('lesson.start.connect.signIn', { name: kindName(c.kind) })
    if (c.state === 'error') return reasonLine(c.code)
    const d = flow.detection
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

  function connectOffer(o: Offer) {
    if (o.kind === 'ollama') void flow.connect(o, ollamaModel)
    else void flow.connect(o)
  }
</script>

{#if show}
  <div class="card" data-testid="connect-card" role="region" aria-labelledby={headingId} bind:this={card}>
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
        {#if o.kind === 'ollama' && o.models.length > 1}
          <label class="field">
            <span>{t('lesson.start.connect.ollamaModel')}</span>
            <select value={ollamaModel} onchange={(e) => (ollamaChoice = e.currentTarget.value)}>
              {#each o.models as m (m)}
                <option value={m}>{m}</option>
              {/each}
            </select>
          </label>
        {/if}
      {/each}
      <Button variant="ghost" size="sm" data-testid="connect-key" onclick={() => router.go('settings', 'models')}>
        {t('lesson.start.connect.key')}
      </Button>
    </div>

    {#if ollama && ollamaModels.length === 0}
      <div class="note">
        <span>{t('lesson.start.connect.noOllamaModels')}</span>
        <Button size="sm" onclick={() => void flow.detect()}>{t('lesson.start.connect.recheck')}</Button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-4);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-xl);
    background: var(--surface);
  }

  .head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-2);
  }

  /* The close button sits in the card's corner and adds no height to the title line. */
  .head :global(button) {
    flex: none;
    margin: -6px -8px -10px 0;
  }

  h2 {
    margin: 0;
    color: var(--text-strong);
    font-size: var(--text-h3);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-tight);
    letter-spacing: var(--tracking-h2);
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
    gap: var(--space-2);
  }

  .field {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    min-width: 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  select {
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

  select:focus-visible {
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
    select {
      min-height: var(--hit);
    }
  }
</style>

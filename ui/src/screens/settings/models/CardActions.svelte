<script lang="ts">
  // The one next step of a program or of Ollama: connect, use, or sign in and check again.
  import { tick, type Snippet } from 'svelte'
  import { modelName } from '../../../lib/data/model-name'
  import { kindName, reasonLine } from '../../../lib/data/tutor-text'
  import { tutor } from '../../../lib/data/tutor.svelte'
  import { t } from '../../../lib/i18n'
  import { Button, NativeSelect, toast } from '../../../lib/ui'
  import { cards } from './cards.svelte'
  import type { Card } from './detected.svelte'
  import RunButton from './RunButton.svelte'

  interface Props {
    card: Card
    /** The main step of the screen: a white button. */
    main?: boolean
    /** The pressed button may be gone afterwards: the owner takes the focus. */
    onsettled: () => void
    /** Further quiet buttons on the same line. */
    children?: Snippet
  }

  let { card, main = false, onsettled, children }: Props = $props()

  const busy = $derived(cards.busy(card.kind))
  const problem = $derived(cards.problem(card.kind))
  const command = $derived(tutor.config?.kinds.find((k) => k.kind === card.kind)?.sign_in ?? '')
  const size = $derived(main ? 'md' : 'sm')
  const variant = $derived(main ? 'primary' : 'secondary')

  let commandEl: HTMLElement | undefined = $state()

  async function run(action: () => Promise<boolean>, announce = false) {
    if (busy) return
    // Read now: a connected program takes these buttons, and the card, off the screen.
    const name = card.profile?.label ?? kindName(card.kind)
    if ((await action()) && announce) toast.show(t('settings.add.connected', { name }))
    await tick()
    if (document.activeElement === null || document.activeElement === document.body) onsettled()
  }

  async function copy() {
    try {
      await navigator.clipboard.writeText(command)
      toast.show(t('lesson.actions.copied'))
    } catch {
      // No clipboard: select the command, so copying it by hand is one key away.
      if (commandEl) window.getSelection()?.selectAllChildren(commandEl)
    }
  }
</script>

{#if card.action === 'signIn'}
  <p class="m-fact line">{t('settings.detected.signInLine')}</p>
  <code class="command" data-testid="detected-command" bind:this={commandEl}>{command}</code>
{:else if card.action === 'connect' && card.models.length > 1}
  <label class="field">
    <span class="m-fact">{t('settings.detected.ollamaModel')}</span>
    <NativeSelect
      class="m-input"
      value={cards.model(card)}
      onchange={(m) => (cards.choice[card.kind] = m)}
      options={card.models.map((m) => ({ value: m, label: modelName(m) }))}
    />
  </label>
{/if}

<div class="m-actions act">
  {#if card.action === 'signIn'}
    <RunButton
      {size}
      {variant}
      data-testid="detected-recheck"
      label={t('settings.detected.recheck')}
      runningLabel={t('settings.detected.testing')}
      running={busy}
      onclick={() => void run(() => cards.recheck(card), true)}
    />
    <Button {size} icon="copy" onclick={() => void copy()}>{t('settings.detected.copy')}</Button>
  {:else if card.action === 'connect'}
    <RunButton
      {size}
      {variant}
      data-testid="detected-use"
      label={t('settings.detected.use')}
      runningLabel={t('settings.detected.testing')}
      running={busy}
      onclick={() => void run(() => cards.connect(card), true)}
    />
  {:else if card.action === 'use'}
    <Button {size} {variant} data-testid="detected-use" onclick={() => void run(() => cards.use(card))}>{t('settings.detected.useAgain')}</Button>
  {/if}
  {@render children?.()}
</div>

<p class="sr-only" role="status">{busy ? t('settings.detected.testing') : ''}</p>
{#if problem && !busy}<p class="m-bad" role="alert">{reasonLine(problem)}</p>{/if}

<style>
  .line {
    margin-bottom: var(--space-2);
  }

  .field {
    display: grid;
    gap: var(--space-1);
    max-width: 280px;
    margin-bottom: var(--space-3);
  }

  .command {
    display: block;
    width: fit-content;
    max-width: 100%;
    margin-bottom: var(--space-3);
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-md);
    background: var(--surface);
    color: var(--text-strong);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    user-select: all;
  }
</style>

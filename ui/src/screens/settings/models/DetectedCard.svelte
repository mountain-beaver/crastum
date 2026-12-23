<script lang="ts">
  // One program or Ollama: what it is, its status (shape and text), and the one next step.
  import { tick } from 'svelte'
  import { kindName, reasonLine } from '../../../lib/data/tutor-text'
  import { t } from '../../../lib/i18n'
  import { Button, Icon, Tag, toast, type IconName } from '../../../lib/ui'
  import type { Card, CardStatus } from './detected.svelte'

  interface Props {
    card: Card
    busy: boolean
    problem: string | null
    /** The sign-in command of this kind. */
    command: string
    model: string
    onmodel: (model: string) => void
    onconnect: () => Promise<void>
    onuse: () => Promise<void>
    onrecheck: () => Promise<void>
  }

  let { card, busy, problem, command, model, onmodel, onconnect, onuse, onrecheck }: Props = $props()

  const STATUS: Record<Exclude<CardStatus, 'unknown'>, { icon: IconName; tone: 'neutral' | 'success' | 'warning' }> = {
    looking: { icon: 'clock-3', tone: 'neutral' },
    ready: { icon: 'circle-check', tone: 'success' },
    signIn: { icon: 'lock', tone: 'warning' },
    missing: { icon: 'circle-dashed', tone: 'neutral' },
    broken: { icon: 'circle-x', tone: 'warning' },
  }

  let heading: HTMLHeadingElement | undefined = $state()
  let commandEl: HTMLElement | undefined = $state()

  /** The pressed button may be gone afterwards: the focus then stays on the card. */
  async function run(action: () => Promise<void>) {
    if (busy) return
    await action()
    await tick()
    if (document.activeElement === null || document.activeElement === document.body) {
      heading?.focus({ preventScroll: true })
    }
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

<li class="m-card card" data-testid="detected-card" data-kind={card.kind} data-status={card.status}>
  <div class="top">
    <span class="m-tile" aria-hidden="true"><Icon name={card.kind === 'ollama' ? 'circuit-board' : 'code-xml'} /></span>
    <div class="text">
      <h3 class="m-name" tabindex="-1" bind:this={heading}>{kindName(card.kind)}</h3>
      <p class="m-fact">{t(`settings.detected.fact.${card.kind}`)}</p>
    </div>
    <div class="m-actions state">
      {#if card.status !== 'unknown'}
        <Tag tone={STATUS[card.status].tone}>
          <span class="m-badge"><Icon name={STATUS[card.status].icon} />{t(`settings.detected.${card.status}`)}</span>
        </Tag>
      {/if}
      {#if card.active}
        <Tag tone="current"><span class="m-badge"><Icon name="check" />{t('settings.detected.active')}</span></Tag>
      {/if}
    </div>
  </div>

  {#if card.kind === 'ollama' && card.status === 'ready' && card.models.length === 0 && !card.profile}
    <p class="m-fact">{t('settings.detected.noModels')}</p>
  {/if}

  {#if card.action === 'signIn'}
    <p class="m-fact">{t('settings.detected.signInLine')}</p>
    <code class="command" data-testid="detected-command" bind:this={commandEl}>{command}</code>
    <div class="m-actions foot">
      <Button size="sm" icon="copy" onclick={() => void copy()}>{t('settings.detected.copy')}</Button>
      <Button size="sm" data-testid="detected-recheck" aria-busy={busy} aria-disabled={busy} onclick={() => void run(onrecheck)}>
        {busy ? t('settings.detected.testing') : t('settings.detected.recheck')}
      </Button>
    </div>
  {:else if card.action === 'connect'}
    {#if card.models.length > 1}
      <label class="field">
        <span class="m-fact">{t('settings.detected.ollamaModel')}</span>
        <select class="m-input" value={model} onchange={(e) => onmodel(e.currentTarget.value)}>
          {#each card.models as m (m)}<option value={m}>{m}</option>{/each}
        </select>
      </label>
    {/if}
    <div class="m-actions foot">
      <Button variant="primary" size="sm" data-testid="detected-use" aria-busy={busy} aria-disabled={busy} onclick={() => void run(onconnect)}>
        {busy ? t('settings.detected.testing') : t('settings.detected.use')}
      </Button>
    </div>
  {:else if card.action === 'use'}
    <div class="m-actions foot">
      <Button size="sm" data-testid="detected-use" onclick={() => void run(onuse)}>{t('settings.detected.useAgain')}</Button>
    </div>
  {/if}

  <p class="sr-only" role="status">{busy ? t('settings.detected.testing') : ''}</p>
  {#if problem && !busy}<p class="m-bad" role="alert">{reasonLine(problem)}</p>{/if}
</li>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .top {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-3);
  }

  /* The status sits at the right and drops under the name when there is no room. */
  .text {
    flex: 1 1 12rem;
    min-width: 0;
  }

  .state {
    margin-left: auto;
  }

  .foot {
    margin-top: auto;
  }

  .field {
    display: grid;
    gap: var(--space-1);
  }

  .command {
    display: block;
    padding: var(--space-2) var(--space-3);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text-strong);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    user-select: all;
  }
</style>

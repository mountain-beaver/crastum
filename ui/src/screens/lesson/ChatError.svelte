<script lang="ts">
  // Why a chat request failed, in plain words, with the one or two actions that help.
  import { onDestroy } from 'svelte'
  import type { ProviderKind } from '../../lib/bridge/tutor'
  import { reasonLine } from '../../lib/data/tutor-text'
  import { t, type MessageKey } from '../../lib/i18n'
  import { Button, Icon, IconButton } from '../../lib/ui'
  import { afterReset, errorPlan, rateLimitLine, type ErrorAction } from './chat-errors'

  interface Props {
    /** Reason code (docs/tutor.md, "Reason codes"), or `unanswered` for a question without a reply. */
    code: string
    /** Some of the reply arrived and stays above this card. */
    partial?: boolean
    /** A system proxy is set on this computer and not used by Crastum. */
    proxyIgnored?: boolean
    /** Subscription CLI program that hit its limit (for `cli_rate_limited`). */
    limitKind?: ProviderKind | null
    /** Epoch ms when every used-up window of that subscription opens again. */
    resetAt?: number | null
    /** Sign-in command of the active CLI, if it has one. */
    command?: string | null
    /** Another connected provider can be chosen. */
    canSwitch?: boolean
    /** The topic works offline too (a built-in topic). */
    canOffline?: boolean
    disabled?: boolean
    onretry: () => void
    onswitch: () => void
    onmodels: () => void
    onskills: () => void
    onguided: () => void
    /** To what blocks the chat: the open task, or the paused check in Review. */
    onfinish: () => void
    onoffline: () => void
  }

  let {
    code,
    partial = false,
    proxyIgnored = false,
    limitKind = null,
    resetAt = null,
    command = null,
    canSwitch = false,
    canOffline = false,
    disabled = false,
    onretry,
    onswitch,
    onmodels,
    onskills,
    onguided,
    onfinish,
    onoffline,
  }: Props = $props()

  const LABELS = {
    retry: 'lesson.error.retry',
    switch: 'lesson.error.switch',
    models: 'lesson.error.models',
    skills: 'lesson.error.skills',
    guided: 'lesson.error.guided',
    finish: 'lesson.error.finish',
    review: 'lesson.error.review',
    offline: 'lesson.error.offline',
  } as const satisfies Record<ErrorAction, MessageKey>

  // Re-check once the reset moment arrives so a past time disappears while the card is on screen.
  let now = $state(Date.now())
  $effect(() => {
    now = Date.now()
    return afterReset(resetAt, () => {
      now = Date.now()
    })
  })

  const plan = $derived(errorPlan(code, { canSwitch, canOffline, command }))
  const role = $derived(plan.tone === 'quiet' ? 'status' : 'alert')
  const sentence = $derived.by(() => {
    const base =
      code === 'cancelled'
        ? t('lesson.chat.stopped')
        : code === 'unanswered'
          ? t('lesson.chat.waiting')
          : (rateLimitLine(code, limitKind, resetAt, now) ?? reasonLine(code))
    // The partial note sits in the same paragraph, except when the learner stopped the reply.
    return partial && code !== 'cancelled' ? `${t('lesson.error.partial')} ${base}` : base
  })

  let copied = $state(false)
  let cmdEl: HTMLElement | undefined = $state()
  let copyTimer: ReturnType<typeof setTimeout> | undefined

  onDestroy(() => {
    if (copyTimer) clearTimeout(copyTimer)
  })

  async function copyCommand() {
    if (!command) return
    try {
      await navigator.clipboard.writeText(command)
      copied = true
      if (copyTimer) clearTimeout(copyTimer)
      copyTimer = setTimeout(() => {
        copied = false
        copyTimer = undefined
      }, 2000)
    } catch {
      // Clipboard is unavailable or refused: select the text so a manual copy is one key away.
      selectCommand()
    }
  }

  function selectCommand() {
    if (!cmdEl) return
    const selection = window.getSelection()
    if (!selection) return
    const range = document.createRange()
    range.selectNodeContents(cmdEl)
    selection.removeAllRanges()
    selection.addRange(range)
  }

  function act(action: ErrorAction) {
    switch (action) {
      case 'retry':
        onretry()
        break
      case 'switch':
        onswitch()
        break
      case 'models':
        onmodels()
        break
      case 'skills':
        onskills()
        break
      case 'guided':
        onguided()
        break
      case 'finish':
      case 'review':
        onfinish()
        break
      case 'offline':
        onoffline()
        break
    }
  }
</script>

<div class="card {plan.tone}" {role} data-testid="chat-error" data-code={code}>
  <span class="mark"><Icon name={plan.tone === 'quiet' ? 'info' : 'circle-alert'} /></span>
  <div class="body">
    <p class="text">{sentence}</p>
    {#if proxyIgnored}
      <p class="text" data-testid="chat-error-proxy">{t('lesson.error.proxyIgnored')}</p>
    {/if}
    {#if plan.tone !== 'quiet'}
      <p class="meta">{t('lesson.error.code', { code })}</p>
    {/if}
    {#if plan.command && command}
      <div class="signin">
        <p class="hint">{t('lesson.error.signIn')}</p>
        <div class="cmd-row">
          <div class="command">
            <code class="cmd" bind:this={cmdEl}>{command}</code>
          </div>
          <IconButton
            icon={copied ? 'check' : 'copy'}
            size="sm"
            label={t('lesson.error.copyCommand')}
            onclick={() => void copyCommand()}
            data-testid="chat-error-copy"
          />
        </div>
      </div>
    {/if}
    <div class="actions">
      {#each plan.actions as action, i (action)}
        <Button
          size="sm"
          variant={i === 0 ? 'secondary' : 'quiet'}
          disabled={disabled && (action === 'retry' || action === 'switch' || action === 'offline')}
          onclick={() => act(action)}
          data-testid="chat-error-{action}"
        >
          {t(LABELS[action])}
        </Button>
      {/each}
    </div>
  </div>
</div>

<style>
  .card {
    --tone: var(--text-muted);
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
    max-width: 100%;
    padding: var(--space-3) var(--space-4);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-md);
    background: var(--surface);
    animation: settle var(--dur-base) var(--ease-out);
  }

  .card.quiet {
    --tone: var(--text-muted);
  }

  .card.warning {
    --tone: var(--warning);
  }

  .card.danger {
    --tone: var(--danger);
  }

  @keyframes settle {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  .mark {
    display: inline-grid;
    place-items: center;
    flex: none;
    color: var(--tone);
    padding-top: 1px;
  }

  .mark :global(.icon) {
    width: var(--icon);
    height: var(--icon);
  }

  .body {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    flex: 1 1 auto;
    min-width: 0;
  }

  .text {
    margin: 0;
    color: var(--text);
    font-size: var(--text-small);
    line-height: var(--leading-body);
  }

  .meta {
    margin: calc(var(--space-1) * -1) 0 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: var(--leading-body);
  }

  .signin {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
  }

  .hint {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: var(--leading-body);
  }

  .cmd-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }

  .command {
    flex: 1 1 auto;
    min-width: 0;
    max-width: 100%;
    border: var(--border) solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--bg);
    overflow-x: auto;
  }

  .cmd {
    display: block;
    padding: var(--space-1) var(--space-2);
    color: var(--text-strong);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
    line-height: var(--leading-body);
    white-space: pre;
    user-select: text;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  @media (pointer: coarse) {
    .actions :global(button) {
      min-height: var(--hit);
    }
  }
</style>

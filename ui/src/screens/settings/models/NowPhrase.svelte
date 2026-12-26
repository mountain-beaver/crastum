<script lang="ts">
  // The one large phrase of the screen: what is going on, one line of facts and the next steps.
  // What it speaks of is decided in makers.ts.
  import { tick, type Snippet } from 'svelte'
  import type { ProviderView } from '../../../lib/bridge/tutor'
  import { subscriptions } from '../../../lib/data/subscriptions.svelte'
  import { reasonLine } from '../../../lib/data/tutor-text'
  import { t } from '../../../lib/i18n'
  import { Button, Icon } from '../../../lib/ui'
  import { find } from '../find.svelte'
  import CardActions from './CardActions.svelte'
  import type { ConnectedActions } from './connected.svelte'
  import { stepOf, type Phrase, type RowKey } from './makers'
  import { enter, fold, leave, unfold } from './motion'
  import RunButton from './RunButton.svelte'
  import LimitList from './LimitList.svelte'
  import { cardFacts, phraseTitle, providerFacts } from './words'

  interface Props {
    phrase: Phrase
    actions: ConnectedActions
    activeId: string | null
    /** Names that other jobs still go to while nothing answers. */
    bound: string
    /** The ways and connections of the maker in the phrase are shown. */
    open: boolean
    onmore: () => void
    onedit: (p: ProviderView) => void
    onoffline: () => void
    onretry: () => void
    panel: Snippet<[RowKey]>
  }

  let { phrase, actions, activeId, bound, open, onmore, onedit, onoffline, onretry, panel }: Props = $props()
  const uid = $props.id()

  const provider = $derived(phrase.provider)
  const card = $derived(phrase.card)
  const limits = $derived(provider && !provider.has_key ? (subscriptions.of(provider.kind)?.limits ?? []) : [])
  const state = $derived(phrase.state)
  const active = $derived(!!provider && provider.id === activeId)
  const step = $derived(stepOf(phrase))
  const test = $derived(provider ? actions.tests[provider.id] : undefined)
  const problem = $derived(provider ? actions.problems[provider.id] : undefined)
  const main = $derived(state === 'ready' ? 'use' : state === 'noKey' ? 'edit' : state === 'failed' || state === 'signIn' ? 'test' : null)
  const warning = $derived.by(() => {
    if (state === 'signIn') return t('settings.answers.needsSignIn')
    // The reason of a test made here stands below.
    return state === 'failed' && provider && !test ? t('settings.answers.testFailed') : ''
  })

  let heading: HTMLHeadingElement | undefined

  export function focus() {
    heading?.focus({ preventScroll: true })
  }

  async function use(p: ProviderView) {
    if (!(await actions.setActive(p.id))) return
    await tick()
    focus()
  }
</script>

{#snippet more()}
  {#if phrase.row}
    <Button variant="quiet" data-testid="answers-manage" aria-expanded={open} aria-controls={open ? `${uid}-panel` : undefined} onclick={onmore}>
      {t('settings.makers.more')}
      <span class="chevron" class:down={open} aria-hidden="true"><Icon name="chevron-down" /></span>
    </Button>
  {/if}
{/snippet}

{#snippet offline()}
  {#if active}
    <Button data-testid="answers-offline" onclick={onoffline}>{t('settings.makers.offline')}</Button>
  {/if}
{/snippet}

<section class="now" data-setting="answers" data-testid="answers-now" data-state={state} data-of={phrase.row} aria-labelledby="{uid}-h">
  <div class="stack">
    {#key `${state}|${phrase.row}`}
      <div class="say" out:leave>
        <h2 class="big" id="{uid}-h" tabindex="-1" in:enter|global={{ part: 0 }} {@attach (el) => void (heading = el as HTMLHeadingElement)}>
          {phraseTitle(phrase)}
        </h2>

        <div in:enter|global={{ part: 1 }}>
          {#if state === 'web'}
            <p class="facts" data-testid="models-web-note">{t('settings.models.webNote')}</p>
          {:else if state === 'unreadable'}
            <p class="facts m-bad" role="alert">{reasonLine('internal')}</p>
          {:else if state === 'looking'}
            <p class="facts">{t('settings.makers.lookingLine')}</p>
          {:else if state === 'offline'}
            <p class="facts">{t('settings.answers.offline')}</p>
          {:else if provider}
            <p class="facts">{providerFacts(provider).join(' · ')}</p>
            {#if limits.length}<div class="limits"><LimitList {limits} /></div>{/if}
          {:else if card}
            <p class="facts">{cardFacts(card).join(' · ')}</p>
          {/if}
          {#if !active && (state === 'ready' || state === 'offline')}
            {#if state === 'ready'}<p class="facts">{t('settings.makers.meanwhile')}</p>{/if}
            {#if bound}<p class="facts">{t('settings.makers.stillBound', { names: bound })}</p>{/if}
          {/if}
          {#if warning}<p class="warn">{warning}</p>{/if}
        </div>

        <div
          class="do"
          in:enter|global={{ part: 2 }}
          data-testid={step ? 'detected-card' : undefined}
          data-kind={step?.kind}
          data-status={step?.status}
        >
          {#if step}
            <CardActions card={step} main onsettled={focus}>
              {@render offline()}
              {@render more()}
            </CardActions>
          {:else if state === 'unreadable'}
            <div class="m-actions act"><Button variant="primary" onclick={onretry}>{t('action.retry')}</Button></div>
          {:else if state === 'offline'}
            <div class="m-actions act">
              <Button variant="primary" data-testid="answers-switch" onclick={() => find.open({ id: 'add-provider', section: 'models' })}>
                {t('settings.answers.connect')}
              </Button>
            </div>
          {:else if provider}
            <div class="m-actions act">
              {#if !active}
                <Button variant={main === 'use' ? 'primary' : 'secondary'} data-testid="answers-use" onclick={() => void use(provider)}>
                  {t('settings.detected.useAgain')}
                </Button>
              {/if}
              {#if main === 'edit'}
                <Button variant="primary" data-testid="answers-edit" onclick={() => onedit(provider)}>{t('settings.answers.addKey')}</Button>
              {/if}
              <RunButton
                variant={main === 'test' ? 'primary' : 'secondary'}
                data-testid="answers-test"
                label={t('settings.makers.testAgain')}
                runningLabel={t('settings.provider.testing')}
                running={test?.testing ?? false}
                onclick={() => void actions.test(provider.id)}
              />
              {#if main !== 'edit'}
                <Button data-testid="answers-edit" onclick={() => onedit(provider)}>{t('settings.connected.edit')}</Button>
              {/if}
              {@render offline()}
              {@render more()}
            </div>
          {/if}
        </div>
      </div>
    {/key}
  </div>

  <p class="sr-only" role="status">{phraseTitle(phrase)}</p>
  <!-- One line is kept for the result of a test, so it arrives without a jump. -->
  <div class="result" class:kept={!!provider} role="status">
    {#if test?.code}
      <p class={test.code === 'ok' ? 'm-ok' : 'm-bad'} data-testid="answers-test-result" data-code={test.code}>{reasonLine(test.code)}</p>
    {/if}
  </div>
  {#if problem}<p class="m-bad" role="alert">{reasonLine(problem)}</p>{/if}

  {#if open && phrase.row}
    <div class="reveal" id="{uid}-panel" in:unfold out:fold>
      <div class="inner">{@render panel(phrase.row)}</div>
    </div>
  {/if}

  {#if state !== 'web'}
    <div class="notes">
      {#if active}<p class="m-fact" data-testid="consent-line">{t('settings.answers.sending')}</p>{/if}
      <Button variant="quiet" size="sm" icon="history" onclick={() => find.open({ id: 'meter', section: 'privacy' })}>
        {t('settings.meter.title')}
      </Button>
    </div>
  {/if}
</section>

<style>
  .limits {
    margin-top: var(--space-3);
  }

  .now {
    margin-top: clamp(0px, 4vh, var(--space-10));
    border-radius: var(--radius-lg);
  }

  /* The old phrase and the new one lie on each other while they pass. */
  .stack {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
  }

  .say {
    grid-area: 1 / 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .big {
    max-width: 15em;
    color: var(--text-strong);
    font-size: var(--text-display);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-display);
    line-height: 1.06;
    text-wrap: balance;
  }

  .big:focus-visible {
    outline-offset: 4px;
  }

  .facts {
    max-width: 40em;
    margin-top: 14px;
    color: var(--text-muted);
    font-size: var(--text-lead);
    line-height: 1.5;
  }

  .facts + .facts {
    margin-top: var(--space-1);
  }

  .facts.m-bad {
    color: var(--danger);
  }

  .warn {
    margin-top: var(--space-2);
    color: var(--warning);
    font-size: var(--text-small);
  }

  .do {
    margin-top: var(--space-6);
  }

  .do:empty {
    display: none;
  }

  .do :global(.act .btn) {
    min-height: max(38px, var(--control-h));
    padding: 0 var(--space-4);
    border-radius: 9px;
    font-size: var(--text-nav);
  }

  .chevron {
    display: inline-grid;
    margin-left: var(--space-1);
    vertical-align: middle;
    transition: transform var(--dur-base) var(--ease-spring);
  }

  .chevron.down {
    transform: rotate(180deg);
  }

  .result.kept {
    min-height: 26px;
    padding-top: var(--space-1);
  }

  .reveal {
    display: grid;
    grid-template-rows: 1fr;
  }

  .inner {
    min-height: 0;
    margin: 0 calc(-1 * var(--space-3));
    padding: 0 var(--space-3);
    overflow: hidden;
  }

  /* Under the phrase the panel starts at the left edge of the words. */
  .inner :global(.panel) {
    padding-top: var(--space-6);
    padding-left: 0;
  }

  .notes {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-1);
    max-width: 40em;
    margin-top: var(--space-2);
  }

  .notes :global(.btn) {
    max-width: 100%;
    margin-left: -10px;
    text-align: left;
    white-space: normal;
  }
</style>

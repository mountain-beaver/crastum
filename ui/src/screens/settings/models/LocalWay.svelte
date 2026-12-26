<script lang="ts">
  // The way through a program on this computer (or Ollama): what was found and the next step.
  import { kindName, reasonLine } from '../../../lib/data/tutor-text'
  import { t } from '../../../lib/i18n'
  import CardActions from './CardActions.svelte'
  import type { Card } from './detected.svelte'

  let { card }: { card: Card } = $props()
  let heading: HTMLHeadingElement | undefined = $state()

  const noModels = $derived(card.kind === 'ollama' && card.status === 'ready' && card.models.length === 0 && !card.profile)
  const unseen = $derived(card.kind === 'opencode_cli' && card.status === 'ready' && card.models.length === 0 && !card.profile)
  const install = $derived(card.status === 'missing' || card.status === 'broken')
</script>

<div class="way" data-testid="detected-card" data-kind={card.kind} data-status={card.status}>
  <div class="head">
    <div class="who">
      <h3 class="m-name" tabindex="-1" bind:this={heading}>{kindName(card.kind)}</h3>
      <p class="m-fact">{t(`settings.detected.fact.${card.kind}`)}</p>
    </div>
    <p class="m-fact state" class:good={card.status === 'ready'} class:wait={card.status === 'signIn' || card.status === 'broken'}>
      {#if card.status !== 'unknown'}{t(`settings.detected.${card.status}`)}{/if}
      {#if card.active}<span class="m-fact">{t('settings.detected.active')}</span>{/if}
    </p>
  </div>
  {#if noModels}<p class="m-fact">{t('settings.detected.noModels')}</p>{/if}
  {#if unseen}<p class="m-fact">{reasonLine('cli_sign_in_unseen')}</p>{/if}
  {#if install}<p class="m-fact">{t('settings.makers.installHelp', { program: kindName(card.kind) })}</p>{/if}
  {#if card.status !== 'missing' && card.status !== 'broken'}
    <CardActions {card} onsettled={() => heading?.focus({ preventScroll: true })} />
  {/if}
</div>

<style>
  .way {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-2);
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-1) var(--space-4);
  }

  .who {
    flex: 1 1 200px;
    min-width: 0;
  }

  .state {
    display: flex;
    gap: var(--space-2);
  }

  .good {
    color: var(--success);
  }

  .wait {
    color: var(--warning);
  }
</style>

<script lang="ts">
  // One connected provider: who it is, whether it answers, and everything to do with it.
  import { tick } from 'svelte'
  import type { ProviderView } from '../../../lib/bridge/tutor'
  import { planText, subscriptions } from '../../../lib/data/subscriptions.svelte'
  import { tutor } from '../../../lib/data/tutor.svelte'
  import { kindName, reasonLine } from '../../../lib/data/tutor-text'
  import { t } from '../../../lib/i18n'
  import { Button } from '../../../lib/ui'
  import type { ConnectedActions } from './connected.svelte'
  import LimitList from './LimitList.svelte'
  import RunButton from './RunButton.svelte'

  interface Props {
    provider: ProviderView
    actions: ConnectedActions
    onedit: () => void
    onremove: () => void
  }

  let { provider: p, actions, onedit, onremove }: Props = $props()
  const uid = $props.id()

  const active = $derived(tutor.active?.id === p.id)
  const own = $derived(p.has_key ? undefined : subscriptions.of(p.kind))
  const plan = $derived(planText(p.kind, own?.plan))
  const test = $derived(actions.tests[p.id])
  const problem = $derived(actions.problems[p.id])

  let heading: HTMLHeadingElement | undefined = $state()

  async function setActive() {
    if (!(await actions.setActive(p.id))) return
    await tick()
    // The button is gone: the focus stays on this provider while it is still on screen.
    heading?.focus({ preventScroll: true })
  }
</script>

<li class="profile" data-testid="provider-row" data-id={p.id} data-kind={p.kind}>
  <div class="head">
    <h3 class="m-name" id="{uid}-name" tabindex="-1" bind:this={heading}>{p.label}</h3>
    {#if active}<span class="m-ok" data-testid="provider-active">{t('settings.connected.active')}</span>{/if}
  </div>
  <p class="m-fact">
    {t('settings.models.providerFact', { kind: kindName(p.kind), model: p.model || t('settings.models.defaultModel') })}
  </p>
  {#if plan || own?.limits.length}
    {#if plan}<p class="m-fact">{plan}</p>{/if}
    <LimitList limits={own?.limits ?? []} />
  {/if}
  <p class="m-fact" data-testid="provider-key-state" data-has-key={p.has_key}>
    {#if p.has_key}
      {t('settings.models.keySet')} · {p.key_persistent ? t('settings.provider.keyPersistent') : t('settings.provider.keyMemory')}
    {:else}
      {tutor.needsKey(p) ? t('settings.models.noKey') : t('settings.models.noKeyNeeded')}
    {/if}
  </p>

  <div class="m-actions act">
    {#if !active}
      <Button size="sm" data-testid="provider-set-active" aria-describedby="{uid}-name" onclick={() => void setActive()}>
        {t('settings.connected.setActive')}
      </Button>
    {/if}
    <RunButton
      size="sm"
      data-testid="provider-test"
      aria-describedby="{uid}-name"
      label={t('settings.connected.test')}
      runningLabel={t('settings.provider.testing')}
      running={test?.testing ?? false}
      onclick={() => void actions.test(p.id)}
    />
    <Button size="sm" data-testid="provider-edit" aria-describedby="{uid}-name" onclick={onedit}>{t('settings.connected.edit')}</Button>
    <Button variant="quiet" size="sm" data-testid="provider-remove" aria-describedby="{uid}-name" onclick={onremove}>
      {t('settings.connected.remove')}
    </Button>
  </div>

  <div role="status">
    {#if test?.code}
      <p class={test.code === 'ok' ? 'm-ok' : 'm-bad'} data-testid="provider-test-result" data-code={test.code}>
        {reasonLine(test.code)}
      </p>
      {#if test.models?.length}
        <p class="m-fact">{t('settings.provider.models', { models: test.models.slice(0, 8).join(', ') })}</p>
      {/if}
    {/if}
  </div>
  {#if problem}<p class="m-bad" role="alert">{reasonLine(problem)}</p>{/if}
</li>

<style>
  .profile {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-1) var(--space-3);
  }

  .act {
    margin-top: var(--space-2);
  }

  [role='status']:not(:empty) {
    margin-top: var(--space-2);
  }
</style>

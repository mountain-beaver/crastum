<script lang="ts">
  // One provider: who it is, whether it answers, when it asks before sending, and its actions.
  import { tick } from 'svelte'
  import type { ConsentPolicy, ProviderView } from '../../../lib/bridge/tutor'
  import { tutor } from '../../../lib/data/tutor.svelte'
  import { kindName, reasonLine } from '../../../lib/data/tutor-text'
  import { t } from '../../../lib/i18n'
  import { Button, Icon, Tag } from '../../../lib/ui'
  import { POLICIES, type ConnectedActions } from './connected.svelte'

  interface Props {
    provider: ProviderView
    actions: ConnectedActions
    onedit: () => void
    onremove: () => void
  }

  let { provider: p, actions, onedit, onremove }: Props = $props()
  const uid = $props.id()

  const active = $derived(tutor.active?.id === p.id)
  const needsKey = $derived(tutor.needsKey(p))
  const test = $derived(actions.tests[p.id])
  const problem = $derived(actions.problems[p.id])

  let heading: HTMLHeadingElement | undefined = $state()

  async function setActive() {
    if (!(await actions.setActive(p.id))) return
    await tick()
    // The button is gone: the focus stays on this provider.
    heading?.focus({ preventScroll: true })
  }

  async function onpolicy(select: HTMLSelectElement) {
    if (!(await actions.setPolicy(p, select.value as ConsentPolicy))) select.value = p.consent_policy
  }
</script>

<li class="m-card row" data-testid="provider-row" data-id={p.id} data-kind={p.kind}>
  <div class="top">
    <div class="who">
      <h3 class="m-name" id="{uid}-name" tabindex="-1" bind:this={heading}>{p.label}</h3>
      <p class="m-fact">
        {t('settings.models.providerFact', { kind: kindName(p.kind), model: p.model || t('settings.models.defaultModel') })}
      </p>
      <p class="m-fact" data-testid="provider-key-state" data-has-key={p.has_key}>
        {#if p.has_key}
          {t('settings.models.keySet')} · {p.key_persistent ? t('settings.provider.keyPersistent') : t('settings.provider.keyMemory')}
        {:else}
          {needsKey ? t('settings.models.noKey') : t('settings.models.noKeyNeeded')}
        {/if}
      </p>
    </div>
    {#if active}
      <span data-testid="provider-active">
        <Tag tone="current"><span class="m-badge"><Icon name="check" />{t('settings.connected.active')}</span></Tag>
      </span>
    {:else}
      <Button size="sm" data-testid="provider-set-active" aria-describedby="{uid}-name" onclick={() => void setActive()}>
        {t('settings.connected.setActive')}
      </Button>
    {/if}
  </div>

  <div class="policy">
    <label class="m-fact" for="{uid}-policy">{t('settings.connected.policy')}</label>
    <select
      id="{uid}-policy"
      class="m-input select"
      data-testid="provider-policy"
      value={p.consent_policy}
      aria-describedby="{uid}-name {uid}-fact"
      onchange={(e) => void onpolicy(e.currentTarget)}
    >
      {#each POLICIES as policy (policy)}<option value={policy}>{t(`settings.connected.policy.${policy}`)}</option>{/each}
    </select>
    <p class="m-fact line" id="{uid}-fact">{t(`settings.connected.policyFact.${p.consent_policy}`)}</p>
  </div>

  <div class="m-actions">
    <Button
      size="sm"
      icon="refresh-cw"
      data-testid="provider-test"
      aria-describedby="{uid}-name"
      aria-busy={test?.testing ?? false}
      aria-disabled={test?.testing ?? false}
      onclick={() => void actions.test(p.id)}>{test?.testing ? t('settings.provider.testing') : t('settings.connected.test')}</Button
    >
    <Button size="sm" icon="pencil-line" data-testid="provider-edit" aria-describedby="{uid}-name" onclick={onedit}>
      {t('settings.connected.edit')}
    </Button>
    <Button variant="quiet" size="sm" icon="trash-2" data-testid="provider-remove" aria-describedby="{uid}-name" onclick={onremove}>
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
  .row {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .who {
    flex: 1 1 200px;
    min-width: 0;
  }

  .policy {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-3);
    padding-top: var(--space-3);
    border-top: var(--border) solid var(--line);
  }

  .select {
    width: auto;
    max-width: 100%;
  }

  .line {
    flex-basis: 100%;
  }
</style>

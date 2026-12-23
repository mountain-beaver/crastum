<script lang="ts">
  // The configured providers, one card each. Removing asks first (D-53).
  import { tick } from 'svelte'
  import type { ProviderView } from '../../../lib/bridge/tutor'
  import { tutor } from '../../../lib/data/tutor.svelte'
  import { t } from '../../../lib/i18n'
  import { Button, Dialog, Empty, toast } from '../../../lib/ui'
  import ConnectedRow from './ConnectedRow.svelte'
  import { focusAfterRemove, type ConnectedActions } from './connected.svelte'

  interface Props {
    actions: ConnectedActions
    onedit: (p: ProviderView) => void
  }

  let { actions, onedit }: Props = $props()
  const uid = $props.id()
  const providers = $derived(tutor.config?.providers ?? [])

  let section: HTMLElement | undefined = $state()
  let asking: ProviderView | null = $state.raw(null)
  let open = $state(false)
  let confirmed = false

  function ask(p: ProviderView) {
    asking = p
    confirmed = false
    open = true
  }

  async function onclose() {
    const p = asking
    if (!confirmed || !p) return
    confirmed = false
    const next = focusAfterRemove(
      providers.map((x) => x.id),
      p.id,
    )
    if (!(await actions.remove(p.id))) return
    toast.show(t('settings.provider.removed'))
    await tick()
    const rows = [...(section?.querySelectorAll<HTMLElement>('[data-testid="provider-row"]') ?? [])]
    const target = rows.find((row) => row.dataset.id === next)?.querySelector('h3') ?? section?.querySelector('h2')
    target?.focus({ preventScroll: true })
  }
</script>

<section class="m-section" aria-labelledby="{uid}-h" bind:this={section} data-setting="providers">
  <div class="m-head">
    <h2 class="m-title" id="{uid}-h" tabindex="-1">{t('settings.connected.title')}</h2>
  </div>
  {#if providers.length === 0}
    <div class="group-box">
      <Empty title={t('settings.models.noProviders')} line={t('settings.models.noProvidersLine')} />
    </div>
  {:else}
    <ul class="m-list group-box">
      {#each providers as p (p.id)}
        <ConnectedRow provider={p} {actions} onedit={() => onedit(p)} onremove={() => ask(p)} />
      {/each}
    </ul>
  {/if}
</section>

<Dialog
  bind:open
  title={t('settings.provider.removeTitle', { label: asking?.label ?? '' })}
  description={t('settings.provider.removeLine')}
  onclose={() => void onclose()}
>
  {#snippet footer()}
    <Button data-initial-focus data-testid="provider-remove-cancel" onclick={() => (open = false)}>{t('action.cancel')}</Button>
    <Button
      variant="primary"
      data-testid="provider-remove-confirm"
      onclick={() => {
        confirmed = true
        open = false
      }}>{t('settings.provider.removeConfirm')}</Button
    >
  {/snippet}
</Dialog>

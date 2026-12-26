<script lang="ts">
  // Removing a provider asks first (D-53), then says where the focus goes.
  import { tick } from 'svelte'
  import type { ProviderView } from '../../../lib/bridge/tutor'
  import { tutor } from '../../../lib/data/tutor.svelte'
  import { t } from '../../../lib/i18n'
  import { Button, Dialog, toast } from '../../../lib/ui'
  import { focusAfterRemove, type ConnectedActions } from './connected.svelte'
  import { rowKeyOf, type RowKey } from './makers'

  interface Props {
    actions: ConnectedActions
    /** The provider is gone: `next` is its neighbour of the same row, `row` that row. */
    onremoved: (next: string | null, row: RowKey) => void
  }

  let { actions, onremoved }: Props = $props()

  let asking: ProviderView | null = $state.raw(null)
  let open = $state(false)
  let confirmed = false

  export function ask(p: ProviderView) {
    asking = p
    confirmed = false
    open = true
  }

  async function onclose() {
    const p = asking
    if (!confirmed || !p) return
    confirmed = false
    const row = rowKeyOf(p)
    const beside = (tutor.config?.providers ?? []).filter((x) => rowKeyOf(x) === row).map((x) => x.id)
    const next = focusAfterRemove(beside, p.id)
    if (!(await actions.remove(p.id))) return
    toast.show(t('settings.provider.removed'))
    await tick()
    onremoved(next, row)
  }
</script>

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

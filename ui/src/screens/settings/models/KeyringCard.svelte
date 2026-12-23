<script lang="ts">
  // Keeping keys in the system keyring, off by default and behind its own consent (D-32).
  import { reasonOf } from '../../../lib/bridge/tutor'
  import { tutor } from '../../../lib/data/tutor.svelte'
  import { reasonLine } from '../../../lib/data/tutor-text'
  import { t } from '../../../lib/i18n'
  import { Button, Sheet, Switch, toast } from '../../../lib/ui'
  import SettingRow from '../SettingRow.svelte'

  const config = $derived(tutor.config)

  let open = $state(false)
  let confirmed = false

  /** The switch flips itself on a click; it is put back to the stored state until that changes. */
  let shown = $state(false)
  const stored = () => tutor.config?.keyring.enabled ?? false
  $effect(() => {
    shown = config?.keyring.enabled ?? false
  })

  function onchange(on: boolean) {
    if (!on) return void set(false)
    shown = stored()
    confirmed = false
    open = true
  }

  async function set(enabled: boolean) {
    const port = tutor.port
    if (!port || !config) return
    try {
      const keyring = await port.keyringSet({ enabled, consent: enabled })
      tutor.config = { ...config, keyring }
      toast.show(t(keyring.enabled ? 'settings.keyring.on' : 'settings.keyring.off'))
    } catch (err) {
      toast.show(reasonLine(reasonOf(err)), { tone: 'alert' })
    }
    await tutor.refreshConfig()
    shown = stored()
  }

  function onclose() {
    if (confirmed) void set(true)
    confirmed = false
  }
</script>

<div class="m-section group-box">
  <SettingRow
    id="keyring"
    title={t('settings.keyring.toggle')}
    fact={config && !config.keyring.available ? t('settings.keyring.unavailable') : t('settings.keyring.fact')}
  >
    {#snippet control()}
      <Switch
        bind:checked={shown}
        label={t('settings.keyring.toggle')}
        hideLabel
        disabled={!config?.keyring.available}
        testid="keyring-toggle"
        {onchange}
      />
    {/snippet}
  </SettingRow>
</div>

<Sheet bind:open title={t('settings.keyring.consentTitle')} description={t('settings.keyring.consentLine')} {onclose} testid="keyring-consent">
  <ul class="explain">
    <li>{t('settings.keyring.consentStored')}</li>
    <li>{t('settings.keyring.consentWhere')}</li>
    <li>{t('settings.keyring.consentOff')}</li>
  </ul>
  {#snippet footer()}
    <Button data-initial-focus onclick={() => (open = false)}>{t('action.cancel')}</Button>
    <Button
      variant="primary"
      data-testid="keyring-consent-confirm"
      onclick={() => {
        confirmed = true
        open = false
      }}>{t('settings.keyring.confirm')}</Button
    >
  {/snippet}
</Sheet>

<style>
  .explain {
    display: grid;
    gap: var(--space-3);
    padding-left: var(--space-5);
    list-style: disc;
    font-size: var(--text-small);
    line-height: 1.5;
  }
</style>

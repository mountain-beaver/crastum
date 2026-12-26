<script lang="ts">
  // Privacy & About: first the state in a sentence or two, then everything that leaves this
  // device and where to change it, then the version, the release check and the licences. Every
  // sentence here is checked against the host: desktop/src/updates.rs, crates/tutor, crates/sync.
  import { version } from '../../../package.json'
  import { data } from '../../lib/data/app.svelte'
  import { openExternal } from '../../lib/data/links'
  import { sync } from '../../lib/data/sync.svelte'
  import { tutor } from '../../lib/data/tutor.svelte'
  import { updates } from '../../lib/data/updates.svelte'
  import { t } from '../../lib/i18n'
  import { Button, Icon, Switch } from '../../lib/ui'
  import RequestLog from './models/RequestLog.svelte'
  import Group from './Group.svelte'
  import { ASSETS, LIBRARIES } from './licences'
  import { openSection } from './page'
  import SettingRow from './SettingRow.svelte'
  import { bucketNow, modelNow, privacyLead } from './summary'

  const uid = $props.id()
  const web = $derived(data.host === 'web')
  const model = $derived({ web, ready: tutor.ready, config: tutor.config })
  const lead = $derived(privacyLead(model))
  const now = $derived(modelNow(model))
  const bucket = $derived(web ? t('settings.privacy.bucket.web') : [t('settings.privacy.bucket.line'), bucketNow(sync.status)].join(' '))
  const release = $derived.by(() => {
    const last = updates.last
    if (web) return t('settings.about.demo')
    if (updates.checking) return t('settings.updates.checking')
    if (last?.status === 'available') return t('settings.updates.available', { version: last.version ?? '' })
    if (last?.status === 'current') return t('settings.updates.current')
    if (last?.status === 'unknown') return t('settings.updates.unknown')
    return t('settings.updates.checkFact')
  })
  const page = $derived(updates.last?.status === 'available' ? updates.last.url : null)

  let listed = $state(false)
</script>

<div class="lead" data-testid="privacy-lead">
  {#each lead as line (line)}<p>{line}</p>{/each}
</div>

{#if !web}<RequestLog />{/if}

<Group title={t('settings.privacy.leaves')}>
  <SettingRow id="leaves" title={t('settings.privacy.model')} fact={[web ? '' : t('settings.privacy.model.line'), now].filter(Boolean).join(' ')}>
    {#snippet control()}
      <Button size="sm" onclick={() => void openSection('models')}>{t('settings.section.models')}</Button>
    {/snippet}
  </SettingRow>
  <SettingRow title={t('settings.privacy.bucket')} fact={bucket}>
    {#snippet control()}
      {#if !web}<Button size="sm" onclick={() => void openSection('data')}>{t('settings.section.data')}</Button>{/if}
    {/snippet}
  </SettingRow>
  <SettingRow id="updates" title={t('settings.privacy.github')} fact={t(web ? 'settings.privacy.github.web' : 'settings.privacy.github.line')}>
    {#snippet control()}
      {#if !web}
        <Switch
          checked={updates.on ?? false}
          disabled={updates.on === null}
          label={t('settings.updates.auto')}
          hideLabel
          testid="updates-auto"
          onchange={(on) => void updates.set(on)}
        />
      {/if}
    {/snippet}
  </SettingRow>
  <SettingRow title={t('settings.privacy.us')} fact={t('settings.privacy.us.line')} />
</Group>

<Group title={t('settings.about')}>
  <SettingRow id="version" title={t('settings.about.version', { version })} fact={release}>
    {#snippet control()}
      {#if !web}
        {#if page}<Button size="sm" icon="square-arrow-out-up-right" data-testid="updates-open" onclick={() => void openExternal(page)}>{t('settings.updates.open')}</Button>{/if}
        <Button size="sm" aria-disabled={updates.checking} aria-busy={updates.checking} data-testid="updates-check" onclick={() => void updates.check()}
          >{t('settings.updates.checkNow')}</Button
        >
      {/if}
    {/snippet}
  </SettingRow>
  <div class="licences" data-setting="licences">
    <SettingRow title={t('settings.about.licences')} fact={t('settings.about.licencesFact')}>
      {#snippet control()}
        <Button size="sm" aria-expanded={listed} aria-controls="{uid}-list" onclick={() => (listed = !listed)}>
          {t('settings.about.thirdParty')}<span class="turn" class:open={listed} aria-hidden="true"><Icon name="chevron-down" /></span>
        </Button>
      {/snippet}
    </SettingRow>
    <div id="{uid}-list" hidden={!listed}>
      {#if listed}
        <ul class="list" data-testid="licences">
          {#each [...LIBRARIES, ...ASSETS] as [name, licence] (name)}
            <li><span>{name}</span><span>{licence}</span></li>
          {/each}
        </ul>
      {/if}
    </div>
  </div>
</Group>

<style>
  .lead {
    margin-bottom: var(--space-6);
    color: var(--text-muted);
    font-size: var(--text-nav);
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  .turn {
    display: inline-grid;
    margin-left: var(--space-1);
    vertical-align: middle;
    transition: transform var(--dur-base) var(--ease-out);
  }

  .turn.open {
    transform: rotate(180deg);
  }

  .list {
    padding: var(--space-2) var(--space-4) var(--space-3);
    border-top: var(--border) solid var(--line);
    font-family: var(--font-mono);
    font-size: var(--text-tiny);
  }

  li {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 0 var(--space-4);
    padding: 3px 0;
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }

  li > :first-child {
    color: var(--text);
  }
</style>

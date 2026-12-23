<script lang="ts">
  // Who answers now, when it asks before sending, and the two next steps: another model, or a
  // test of this one. The consent words follow the policy the host applies (desktop/src/tutor).
  import { kindName, reasonLine } from '../../../lib/data/tutor-text'
  import { tutor } from '../../../lib/data/tutor.svelte'
  import { t } from '../../../lib/i18n'
  import { Button } from '../../../lib/ui'
  import { find } from '../find.svelte'
  import Group from '../Group.svelte'
  import StatusDot from '../StatusDot.svelte'
  import { markLabel, modelMark, policyLine } from '../summary'
  import type { ConnectedActions } from './connected.svelte'

  interface Props {
    actions: ConnectedActions
  }

  let { actions }: Props = $props()
  const uid = $props.id()

  const active = $derived(tutor.active)
  const count = $derived(tutor.config?.providers.length ?? 0)
  const status = $derived(tutor.statusOf())
  const mark = $derived(modelMark(status))
  const test = $derived(active ? actions.tests[active.id] : undefined)
  const problem = $derived.by(() => {
    if (status === 'attention') return t('settings.answers.needsKey')
    if (status === 'signIn') return t('settings.answers.needsSignIn')
    // The reason of a test made here stands below.
    return status === 'failed' && !test ? t('settings.answers.testFailed') : ''
  })

  /** With another provider connected the list is where to switch; else it is where to add one. */
  const toSwitch = () => find.open({ id: count > (active ? 1 : 0) ? 'providers' : 'add-provider', section: 'models' })
</script>

<Group title={t('settings.answers.title')}>
  <div class="now" data-setting="answers" data-testid="answers-now">
    <div class="text">
      {#if !tutor.config}
        <p class="name" id="{uid}-name">{t(tutor.ready ? 'settings.home.modelFailed' : 'settings.home.loading')}</p>
      {:else if active}
        <p class="name" id="{uid}-name">
          {#if mark}<StatusDot tone={mark} label={markLabel(mark, 'models')} />{/if}
          <span>{active.label}</span>
        </p>
        <p class="tech">{kindName(active.kind)} · {active.model || t('settings.models.defaultModel')}</p>
        {#if problem}<p class="warn">{problem}</p>{/if}
        <p class="fact" data-testid="consent-line">{policyLine(active.consent_policy)}</p>
      {:else}
        <p class="name" id="{uid}-name">{t('shell.model.local')}</p>
        <p class="fact">{t('settings.answers.offline')}</p>
      {/if}
      <div role="status">
        {#if test?.code}
          <p class={test.code === 'ok' ? 'm-ok' : 'm-bad'} data-testid="answers-test-result" data-code={test.code}>{reasonLine(test.code)}</p>
        {/if}
      </div>
    </div>
    {#if tutor.config}
      <div class="m-actions">
        <Button size="sm" data-testid="answers-switch" aria-describedby="{uid}-name" onclick={toSwitch}>
          {t(active || count ? 'settings.answers.switch' : 'settings.answers.connect')}
        </Button>
        {#if active}
          <Button
            size="sm"
            data-testid="answers-test"
            aria-describedby="{uid}-name"
            aria-busy={test?.testing ?? false}
            aria-disabled={test?.testing ?? false}
            onclick={() => void actions.test(active.id)}>{test?.testing ? t('settings.provider.testing') : t('settings.connected.test')}</Button
          >
        {/if}
      </div>
    {/if}
  </div>
</Group>

<style>
  .now {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3) var(--space-4);
    padding: 14px var(--space-4);
  }

  .text {
    flex: 1 1 240px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .name {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-strong);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
  }

  .name span {
    min-width: 0;
  }

  .tech {
    margin-top: 2px;
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
  }

  .fact,
  .warn {
    margin-top: var(--space-1);
    font-size: 12.5px;
    line-height: 1.45;
  }

  .fact {
    color: var(--text-muted);
  }

  .warn {
    color: var(--warning);
  }
</style>

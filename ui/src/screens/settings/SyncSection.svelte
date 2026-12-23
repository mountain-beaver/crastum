<script lang="ts">
  // Sync with the learner's own bucket (D-110, docs/sync.md): the state row in the group of the
  // learner's data, the access to the bucket in its own group, and a two-step form. Keys and the passphrase live in this component only,
  // go to the host once and are emptied when the form closes.
  import { onMount, tick, type Snippet } from 'svelte'
  import type { SyncAccess } from '../../lib/bridge/sync'
  import { data } from '../../lib/data/app.svelte'
  import { sync } from '../../lib/data/sync.svelte'
  import { spoken, t, type Say } from '../../lib/i18n'
  import { Button, Dialog, Icon, Sheet, Switch, toast } from '../../lib/ui'
  import { facts } from './facts.svelte'
  import Group from './Group.svelte'
  import { accessProblem, afterTest, passphraseProblem, refusalLine, saveProblem, statusView, type Field, type Problem } from './sync-form'

  interface Props {
    /** The rows about this computer's own copy: they belong to the same group as the state. */
    local: Snippet
  }

  let { local }: Props = $props()
  const uid = $props.id()
  let statusEl: HTMLElement | undefined = $state()
  let actionsEl: HTMLElement | undefined = $state()
  let loadError: Say = $state.raw('')
  /** A run the learner asked for is on its way. */
  let running = $state(false)

  const status = $derived(sync.status && running ? { ...sync.status, state: 'syncing' as const } : sync.status)
  const view = $derived(status && !loadError ? statusView(status, sync.config, data.now) : null)

  async function load() {
    loadError = ''
    try {
      await sync.load()
      facts.syncFailed = false
    } catch (e) {
      facts.syncFailed = true
      loadError = () => refusalLine(e)
    }
  }
  onMount(() => void load())

  /** A button that leaves with a change of state hands its focus to the status. */
  $effect.pre(() => {
    void view
    void loadError
    if (actionsEl?.contains(document.activeElement)) void tick().then(rescueFocus)
  })

  function rescueFocus() {
    if (document.activeElement === document.body) statusEl?.focus()
  }

  function toastRefusal(e: unknown) {
    toast.show(refusalLine(e), { tone: 'alert' })
  }

  async function run() {
    if (running || sync.status?.state === 'syncing') return
    running = true
    try {
      await sync.now()
    } catch (e) {
      toastRefusal(e)
      await load()
    } finally {
      running = false
    }
  }

  // ---------------------------------------------------------------- disconnect

  let asking = $state(false)
  let confirmed = false

  async function onAsked() {
    if (!confirmed) return
    confirmed = false
    statusEl?.focus()
    try {
      await sync.disconnect()
      toast.show(t('settings.sync.disconnected'))
    } catch (e) {
      // The connection may be closed although the keyring kept the access: read what is true.
      toastRefusal(e)
      await load()
    }
  }

  // ---------------------------------------------------------------- form

  const BLANK: SyncAccess = { endpoint: '', bucket: '', region: 'auto', access_key_id: '', secret_access_key: '' }

  let open = $state(false)
  let title = $state('')
  let step: 'access' | 'passphrase' = $state('access')
  let vault: 'none' | 'present' = $state('none')
  let access = $state({ ...BLANK })
  let passphrase = $state('')
  let repeat = $state('')
  let remember = $state(false)
  let busy = $state(false)
  let problem: Problem | null = $state.raw(null)
  /** The field the sheet opens on. */
  let first: Field = $state('endpoint')
  let connected = false
  /** One opening of the form: an answer for an earlier one changes nothing in it. */
  let session = 0

  const keyring = $derived(sync.config?.keyring_available ?? false)

  function openForm() {
    session += 1
    const c = sync.config
    title = t(view?.access === 'reconnect' ? 'settings.sync.reconnect' : view?.access === 'edit' ? 'settings.sync.edit' : 'settings.sync.form.title')
    clear()
    access = { ...BLANK, endpoint: c?.endpoint ?? '', bucket: c?.bucket ?? '', region: c?.region || 'auto' }
    first = c?.endpoint && c.bucket ? 'access_key_id' : 'endpoint'
    busy = false
    connected = false
    open = true
  }

  function clear() {
    step = 'access'
    access = { ...BLANK }
    passphrase = ''
    repeat = ''
    remember = false
    problem = null
  }

  function onFormClosed() {
    clear()
    if (connected) statusEl?.focus()
    else rescueFocus()
  }

  async function focusOn(id: string) {
    await tick()
    document.getElementById(`${uid}-${id}`)?.focus()
  }

  function show(p: Problem) {
    problem = p
    void focusOn(p.field ?? 'problem')
  }

  async function go(next: 'access' | 'passphrase') {
    step = next
    problem = null
    await focusOn(next === 'access' ? 'endpoint' : 'passphrase')
  }

  async function check() {
    const missing = accessProblem(access)
    if (missing) return show(missing)
    const mine = session
    busy = true
    problem = null
    try {
      const next = afterTest(await sync.port.test({ ...access }))
      if (mine !== session || !open) return
      if (next.step === 'access') show(next.problem)
      else {
        vault = next.vault
        await go('passphrase')
      }
    } catch (e) {
      if (mine === session && open) show({ field: null, line: refusalLine(e) })
    } finally {
      if (mine === session) busy = false
    }
  }

  async function save() {
    const refused = passphraseProblem(vault, passphrase, repeat)
    if (refused) return show(refused)
    const mine = session
    const keep = remember && keyring
    busy = true
    problem = null
    try {
      await sync.connect({ ...access, passphrase, create: vault === 'none', remember: keep })
      toast.show(t('settings.sync.connected'))
      if (keep && !sync.config?.remembered) toast.show(t('settings.sync.notRemembered'), { tone: 'alert' })
      if (mine !== session || !open) return
      connected = true
      passphrase = repeat = access.access_key_id = access.secret_access_key = ''
      open = false
    } catch (e) {
      // A form that was closed cannot show it.
      if (mine !== session || !open) toastRefusal(e)
      else show(saveProblem(e))
    } finally {
      if (mine === session) busy = false
    }
  }

  function submit(e: SubmitEvent) {
    e.preventDefault()
    if (busy) return
    void (step === 'access' ? check() : save())
  }
</script>

{#snippet refusal()}
  <p class="error" role="alert" id="{uid}-problem" tabindex="-1" data-testid="sync-problem">{problem?.line}</p>
{/snippet}

{#snippet field(name: Field, label: string, value: string, set: (v: string) => void, secret: boolean, help?: string)}
  <div class="field">
    <label class="label" for="{uid}-{name}">{label}</label>
    <input
      id="{uid}-{name}"
      class="input mono"
      type={secret ? 'password' : 'text'}
      autocomplete="off"
      autocapitalize="off"
      spellcheck="false"
      readonly={busy}
      aria-invalid={problem?.field === name || undefined}
      aria-describedby={[help ? `${uid}-${name}-help` : '', problem?.field === name ? `${uid}-problem` : ''].join(' ').trim() || undefined}
      data-initial-focus={first === name || undefined}
      data-testid="sync-field-{name}"
      {value}
      oninput={(e) => set(e.currentTarget.value)}
    />
    {#if help}<p class="hint" id="{uid}-{name}-help">{help}</p>{/if}
    {#if problem?.field === name}{@render refusal()}{/if}
  </div>
{/snippet}

<div class="sync" bind:this={actionsEl}>
  <Group title={t('settings.data.yours')}>
    <div class="row" data-setting="sync">
      <div
        class="status"
        role="group"
        aria-labelledby="{uid}-title"
        aria-busy={!view && !loadError}
        tabindex="-1"
        data-testid="sync-status"
        data-state={loadError ? 'failed' : (status?.state ?? 'loading')}
        bind:this={statusEl}
      >
        <span class="mark {loadError ? 'warning' : (view?.tone ?? 'neutral')}" aria-hidden="true">
          <Icon name={loadError ? 'circle-alert' : (view?.icon ?? 'refresh-cw')} />
        </span>
        <div class="text">
          <div role="status">
            <p class="name" id="{uid}-title">{loadError ? t('settings.sync') : (view?.title ?? t('settings.home.loading'))}</p>
            {#if loadError}<p class="fact">{spoken(loadError)}</p>{/if}
            {#each view?.messages ?? [] as line (line)}<p class="fact">{line}</p>{/each}
          </div>
          {#each view?.details ?? [] as line (line)}<p class="fact">{line}</p>{/each}
        </div>
      </div>
      <div class="actions">
        {#if loadError}
          <Button size="sm" data-testid="sync-retry" onclick={() => void load()}>{t('action.retry')}</Button>
        {/if}
        {#if view?.run}
          {@const busyRun = status?.state === 'syncing'}
          <Button
            size="sm"
            variant={view.primary === 'run' ? 'primary' : 'secondary'}
            aria-disabled={busyRun}
            aria-busy={busyRun}
            class="sync-wait"
            data-testid="sync-run"
            onclick={() => void run()}>{t(busyRun ? 'settings.sync.syncing' : view.run === 'continue' ? 'settings.sync.continue' : 'settings.sync.now')}</Button
          >
        {/if}
      </div>
    </div>
    {@render local()}
  </Group>

  <Group title={t('settings.sync.group')}>
    {#if view?.access || view?.disconnect}
      <div class="row" data-setting="sync-access">
        <div class="text">
          <p class="name">{t('settings.sync.access')}</p>
          <p class="fact">{t('settings.sync.accessFact')}</p>
        </div>
        <div class="actions">
          {#if view.access}
            <Button size="sm" variant={view.primary === 'access' ? 'primary' : 'secondary'} data-testid="sync-access" onclick={openForm}
              >{t(view.access === 'connect' ? 'settings.sync.connect' : view.access === 'edit' ? 'settings.sync.edit' : 'settings.sync.reconnect')}</Button
            >
          {/if}
          {#if view.disconnect}
            <Button size="sm" variant="quiet" data-testid="sync-disconnect" onclick={() => (asking = true)}>{t('settings.sync.disconnect')}</Button>
          {/if}
        </div>
      </div>
    {/if}
    <p class="note">
      <Icon name="lock" />
      <span>{t('settings.sync.warning')}</span>
    </p>
  </Group>
</div>

<Dialog bind:open={asking} title={t('settings.sync.disconnect.title')} description={t('settings.sync.disconnect.line')} onclose={onAsked}>
  {#snippet footer()}
    <Button data-initial-focus data-testid="sync-disconnect-cancel" onclick={() => (asking = false)}>{t('settings.sync.disconnect.cancel')}</Button>
    <Button
      variant="primary"
      data-testid="sync-disconnect-confirm"
      onclick={() => {
        confirmed = true
        asking = false
      }}>{t('settings.sync.disconnect.confirm')}</Button
    >
  {/snippet}
</Dialog>

<Sheet bind:open {title} onclose={onFormClosed} testid="sync-sheet">
  <form id="{uid}-form" class="form" onsubmit={submit} novalidate data-testid="sync-form" data-step={step}>
    {#if step === 'access'}
      <h3>{t('settings.sync.form.access')}</h3>
      {@render field('endpoint', t('settings.sync.form.endpoint'), access.endpoint, (v) => (access.endpoint = v), false, t('settings.sync.form.endpointHelp'))}
      {@render field('bucket', t('settings.sync.form.bucket'), access.bucket, (v) => (access.bucket = v), false)}
      {@render field('region', t('settings.sync.form.region'), access.region, (v) => (access.region = v), false, t('settings.sync.form.regionHelp'))}
      {@render field('access_key_id', t('settings.sync.form.keyId'), access.access_key_id, (v) => (access.access_key_id = v), false)}
      {@render field('secret_access_key', t('settings.sync.form.secret'), access.secret_access_key, (v) => (access.secret_access_key = v), true, t('settings.sync.form.keyHelp'))}
    {:else}
      <h3>{t(vault === 'none' ? 'settings.sync.form.newTitle' : 'settings.sync.form.existingTitle')}</h3>
      <p>{t(vault === 'none' ? 'settings.sync.form.newLine' : 'settings.sync.form.existingLine')}</p>
      {@render field('passphrase', t('settings.sync.form.passphrase'), passphrase, (v) => (passphrase = v), true)}
      {#if vault === 'none'}
        {@render field('repeat', t('settings.sync.form.repeat'), repeat, (v) => (repeat = v), true)}
        <p class="warn">{t('settings.sync.form.lost')}</p>
      {/if}
      <div class="field">
        <Switch bind:checked={remember} label={t('settings.sync.form.remember')} disabled={!keyring} testid="sync-remember" />
        <p class="hint">{t(keyring ? 'settings.sync.form.rememberFact' : 'settings.sync.form.rememberNone')}</p>
      </div>
    {/if}
    {#if problem && problem.field === null}{@render refusal()}{/if}
  </form>

  {#snippet footer()}
    {#if step === 'access'}
      <Button type="submit" form="{uid}-form" variant="primary" class="sync-wait" aria-disabled={busy} aria-busy={busy} data-testid="sync-check"
        >{t(busy ? 'settings.sync.form.checking' : 'settings.sync.form.check')}</Button
      >
    {:else}
      <Button disabled={busy} data-testid="sync-back" onclick={() => void go('access')}>{t('settings.sync.form.back')}</Button>
      <Button type="submit" form="{uid}-form" variant="primary" class="sync-wait" aria-disabled={busy} aria-busy={busy} data-testid="sync-save"
        >{t(busy ? 'settings.sync.form.connecting' : vault === 'none' ? 'settings.sync.form.create' : 'settings.sync.form.join')}</Button
      >
    {/if}
  {/snippet}
</Sheet>

<style>
  /* The wrapper only holds the two groups for the focus rescue. */
  .sync :global(.group + .group) {
    margin-top: var(--space-6);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
    padding: 14px var(--space-4);
  }

  .status {
    display: flex;
    flex: 1 1 260px;
    align-items: flex-start;
    gap: var(--space-3);
    min-width: 0;
    border-radius: var(--radius-sm);
  }

  .mark {
    display: grid;
    flex: none;
    margin-top: 2px;
    color: var(--text-muted);
  }

  .mark.good {
    color: var(--success);
  }

  .mark.warning {
    color: var(--warning);
  }

  .text {
    flex: 1 1 220px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .name {
    color: var(--text-strong);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
  }

  .fact {
    margin-top: 2px;
    color: var(--text-muted);
    font-size: 12.5px;
    line-height: 1.45;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-left: auto;
  }

  .note {
    display: flex;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    background: var(--tag-warning-bg);
    color: var(--tag-warning-text);
    font-size: 12.5px;
    line-height: 1.45;
  }

  .note :global(.icon) {
    flex: none;
    width: var(--icon-sm);
    height: var(--icon-sm);
    margin-top: 2px;
  }

  /* A running action keeps focus, so it is not `disabled`; it looks the same. */
  :global(.btn.sync-wait[aria-disabled='true']) {
    opacity: 0.45;
    cursor: default;
  }

  .form,
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .field {
    gap: var(--space-1);
  }

  h3 {
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
  }

  .label,
  .hint {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .label {
    font-weight: var(--weight-medium);
  }

  .input {
    min-height: var(--control-h);
    min-width: 0;
    padding: 0 var(--space-3);
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text-strong);
    font-size: var(--text-small);
  }

  .mono {
    font-family: var(--font-mono);
  }

  .error {
    color: var(--danger);
    font-size: var(--text-small);
  }

  .warn {
    color: var(--text);
    font-weight: var(--weight-medium);
  }

  @media (pointer: coarse) {
    .input {
      font-size: 16px;
    }
  }
</style>

<script lang="ts">
  // The provider sheet, for adding and editing: one button, Save & Test. What it does with the
  // fields is in provider-save.svelte.ts.
  import { onDestroy, tick, untrack } from 'svelte'
  import { tutor } from '../../../lib/data/tutor.svelte'
  import { reasonLine } from '../../../lib/data/tutor-text'
  import { t } from '../../../lib/i18n'
  import { Button, Sheet, toast } from '../../../lib/ui'
  import type { Field, ProviderDraft } from './provider-save.svelte'

  interface Props {
    draft: ProviderDraft
    /** The sheet's title. */
    title: string
    /** The sheet has closed; `id` is the provider it was about. */
    onclose?: (id: string) => void
  }

  let { draft, title, onclose }: Props = $props()
  const uid = $props.id()

  let open = $state(true)
  let form: HTMLFormElement | undefined = $state()

  const shape = $derived(draft.shape)
  const keyring = $derived(tutor.config?.keyring.enabled ?? false)
  // Focus starts where typing starts: the key of a known service, else the name.
  const keyFirst = untrack(() => draft.adding && draft.shape.key === 'required' && !draft.shape.endpoint)

  const MISSING: Record<Field, () => string> = {
    label: () => t('settings.provider.label.required'),
    endpoint: () => reasonLine('destination_bad_url'),
    model: () => t('settings.add.modelRequired'),
    key: () => t('settings.add.keyRequired'),
    program: () => t('settings.add.programRequired'),
  }

  onDestroy(() => void draft.close())

  async function submit(e: SubmitEvent) {
    e.preventDefault()
    const result = await draft.submit()
    if (result === 'connected') {
      toast.show(t('settings.add.connected', { name: draft.label.trim() }))
      open = false
    } else if (result === 'invalid') {
      await tick()
      form?.querySelector<HTMLElement>(`[data-field="${draft.invalid}"]`)?.focus()
    }
  }

  function keep() {
    if (!draft.keep()) return
    toast.show(t('settings.provider.saved'))
    open = false
  }

  async function clearKey() {
    if (!(await draft.clearKey())) return
    toast.show(t('settings.provider.keyCleared'))
    await tick()
    form?.querySelector<HTMLElement>('[data-field="key"]')?.focus()
  }

  const invalid = (field: Field) => (draft.invalid === field ? true : undefined)
  const describedBy = (field: Field) => (draft.invalid === field ? `${uid}-error` : undefined)
</script>

<Sheet
  bind:open
  {title}
  description={draft.adding ? t('settings.add.sheetLine') : t('settings.add.editLine')}
  onclose={() => {
    void draft.close()
    onclose?.(draft.id)
  }}
>
  <form class="form" id="{uid}-form" novalidate data-testid="provider-form" onsubmit={submit} bind:this={form}>
    {#if draft.adding}<p class="m-fact">{t('settings.answers.sending')}</p>{/if}
    <div class="field">
      <label class="m-fact" for="{uid}-label">{t('settings.provider.label')}</label>
      <input
        id="{uid}-label"
        class="m-input"
        type="text"
        autocomplete="off"
        maxlength="80"
        placeholder={t('settings.provider.labelPlaceholder')}
        data-testid="provider-label"
        data-field="label"
        aria-invalid={invalid('label')}
        aria-describedby={describedBy('label')}
        readonly={draft.busy}
        bind:value={draft.label}
      />
    </div>

    {#if shape.endpoint}
      <div class="field">
        <label class="m-fact" for="{uid}-endpoint">{t('settings.provider.endpoint')}</label>
        <input
          id="{uid}-endpoint"
          class="m-input m-mono"
          type="url"
          autocomplete="off"
          spellcheck="false"
          data-testid="provider-endpoint"
          data-field="endpoint"
          aria-invalid={invalid('endpoint')}
          aria-describedby={describedBy('endpoint')}
          readonly={draft.busy}
          bind:value={draft.endpoint}
        />
      </div>
    {/if}

    {#if shape.program}
      <div class="field">
        <span class="m-fact" id="{uid}-program">{t('settings.add.program')}</span>
        <p class="path" class:none={!draft.endpoint}>{draft.endpoint || t('settings.add.noProgram')}</p>
        <div>
          <Button
            data-testid="provider-program"
            data-field="program"
            aria-describedby="{uid}-program {draft.invalid === 'program' ? `${uid}-error` : ''}"
            onclick={() => void draft.pickProgram()}>{t('settings.add.pickProgram')}</Button
          >
        </div>
      </div>
      <div class="field">
        <label class="m-fact" for="{uid}-args">{t('settings.add.args')}</label>
        <textarea
          id="{uid}-args"
          class="m-input m-mono args"
          rows="3"
          spellcheck="false"
          aria-describedby="{uid}-args-line"
          readonly={draft.busy}
          bind:value={draft.args}
        ></textarea>
        <p class="m-fact" id="{uid}-args-line">{t('settings.add.argsLine')}</p>
      </div>
    {/if}

    {#if shape.key !== 'none'}
      <div class="field">
        <label class="m-fact" for="{uid}-key">
          {shape.key === 'optional' ? t('settings.add.keyOptional') : t('settings.provider.key')}
        </label>
        <!-- Never prefilled: a saved key does not come back to the page. -->
        <input
          id="{uid}-key"
          class="m-input m-mono"
          type="password"
          autocomplete="off"
          spellcheck="false"
          data-testid="provider-key"
          data-field="key"
          data-initial-focus={keyFirst ? true : undefined}
          aria-invalid={invalid('key')}
          aria-describedby="{uid}-key-line {describedBy('key') ?? ''}"
          readonly={draft.busy}
          bind:value={draft.key}
        />
        <div id="{uid}-key-line">
          {#if draft.saved?.has_key && !draft.keyClears}
            <p class="m-fact">{t('settings.add.keyKept')}</p>
          {/if}
          <p class="m-fact">{keyring ? t('settings.add.keyFactKeyring') : t('settings.add.keyFact')}</p>
        </div>
        {#if draft.keyClears && !draft.key}
          <p class="m-fact warn" role="status" data-testid="provider-key-will-clear">{t('settings.provider.keyWillClear')}</p>
        {/if}
        {#if !draft.adding && draft.saved?.has_key && !draft.keyClears}
          <div>
            <Button size="sm" data-testid="provider-key-clear" aria-disabled={draft.busy} onclick={() => void clearKey()}>
              {t('settings.provider.keyClear')}
            </Button>
          </div>
        {/if}
      </div>
    {/if}

    <div class="field">
      <label class="m-fact" for="{uid}-model">{t('settings.provider.model')}</label>
      <input
        id="{uid}-model"
        class="m-input m-mono"
        type="text"
        autocomplete="off"
        spellcheck="false"
        placeholder={shape.modelRequired ? undefined : t('settings.provider.modelPlaceholder')}
        data-testid="provider-model"
        data-field="model"
        aria-invalid={invalid('model')}
        aria-describedby={describedBy('model')}
        readonly={draft.busy}
        bind:value={draft.model}
      />
    </div>
  </form>

  {#snippet footer()}
    <div class="outcome" id="{uid}-error" role="alert">
      {#if draft.invalid}
        <p class="m-bad" data-testid="provider-error">{MISSING[draft.invalid]()}</p>
      {:else if draft.failure}
        {#if !draft.adding && draft.failure.stored}<p class="m-fact">{t('settings.provider.saved')}</p>{/if}
        <p class="m-bad" data-testid="provider-error" data-code={draft.failure.code}>
          {draft.failure.step === 'test'
            ? t('settings.add.testFailed', { reason: reasonLine(draft.failure.code) })
            : reasonLine(draft.failure.code)}
        </p>
      {/if}
    </div>
    <Button variant="ghost" onclick={() => (open = false)}>{t('action.cancel')}</Button>
    {#if draft.canKeep}
      <Button data-testid="provider-keep" onclick={keep}>{t('settings.add.keepAnyway')}</Button>
    {/if}
    <Button
      type="submit"
      form="{uid}-form"
      variant="primary"
      data-testid="provider-save-test"
      aria-busy={draft.busy}
      aria-disabled={draft.busy}>{draft.busy ? t('settings.add.saving') : t('settings.add.saveTest')}</Button
    >
  {/snippet}
</Sheet>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
  }

  .path {
    color: var(--text-strong);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
    overflow-wrap: anywhere;
  }

  .path.none {
    color: var(--text-muted);
    font-family: var(--font-sans);
  }

  .args {
    padding-block: var(--space-2);
    resize: vertical;
  }

  .warn {
    color: var(--text);
  }

  .outcome {
    flex-basis: 100%;
  }

  .outcome:empty {
    display: none;
  }
</style>

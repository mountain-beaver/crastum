<script lang="ts">
  // The one model picker of the sidebar, Start and the lesson composer: the trigger names who
  // answers, and the popover (a sheet on a phone) opens from it.
  import { tick } from 'svelte'
  import { programName, shownModel } from '../lib/data/model-name'
  import { withPick } from '../lib/data/model-pick'
  import { data } from '../lib/data/app.svelte'
  import { tutor } from '../lib/data/tutor.svelte'
  import { t } from '../lib/i18n'
  import { router } from '../lib/router/router.svelte'
  import { Button, Icon, IconButton } from '../lib/ui'
  import ProviderMark from '../screens/settings/models/ProviderMark.svelte'
  import ModelPicker from './ModelPicker.svelte'
  import { EFFORT_KEYS, effortOf, placePopover, STATUS_KEY } from './model-switcher'

  interface Props {
    onnavigate: () => void
    composer?: boolean
  }
  let { onnavigate, composer = false }: Props = $props()

  const uid = $props.id()
  const web = $derived(data.host === 'web')
  const config = $derived(withPick(tutor.config, tutor.pending))
  const active = $derived(config?.providers.find((p) => p.id === config.slots.cheap))
  const status = $derived(!web && !tutor.ready ? 'checking' : tutor.statusOf(active))
  const wrong = $derived(status !== 'ready' && status !== 'local')
  const model = $derived(active ? shownModel(active.model, active.reported_model) : '')
  const name = $derived(active ? model || programName(active.label) : t('shell.model.local'))
  const effort = $derived(effortOf(active))
  const level = $derived(effort ? t(EFFORT_KEYS[effort][0]) : '')
  /** The provider is always said, also when the eye reads the model only. */
  const label = $derived(
    t('shell.model.label', {
      name: [name, level && t('shell.model.effort.named', { level }), name !== active?.label && active?.label].filter(Boolean).join(', '),
      status: t(STATUS_KEY[status]),
    }),
  )
  const empty = $derived(web || !config?.providers.length)
  let open = $state(false)
  /** A press that began beside the popover: a drag that ends there does not close it. */
  let outside = false
  let button: HTMLButtonElement
  let dialog: HTMLDialogElement | undefined = $state()

  export async function openMenu() {
    if (open) return
    open = true
    await tick()
    if (!open || !dialog) return
    dialog.showModal()
    place()
  }

  export function closeMenu(returnFocus = true) {
    if (!open) return
    open = false
    dialog?.close()
    if (returnFocus) button?.focus({ preventScroll: true })
  }

  /** A phone takes the sheet of the style sheet and ignores these. */
  function place() {
    if (!dialog) return
    const view = { width: document.documentElement.clientWidth, height: document.documentElement.clientHeight }
    const size = empty ? { width: 320, height: dialog.offsetHeight } : { width: 420, height: 480 }
    const at = placePopover(button.getBoundingClientRect(), view, size)
    const px = (n: number | null) => (n === null ? 'auto' : `${n}px`)
    dialog.style.setProperty('--left', px(at.left))
    dialog.style.setProperty('--top', px(at.top))
    dialog.style.setProperty('--bottom', px(at.bottom))
    dialog.style.setProperty('--height', px(at.height))
    dialog.style.setProperty('--origin', at.origin)
  }

  async function retry() {
    await tutor.refreshConfig()
    await tick()
    place()
  }

  function manage() {
    closeMenu()
    router.go('settings', 'models')
    onnavigate()
  }
</script>

<svelte:window onresize={() => open && place()} />

<div class="switcher" class:composer>
  <button bind:this={button} type="button" class="trigger" aria-haspopup="dialog" aria-expanded={open}
    aria-controls={open ? uid : undefined} aria-label={label} aria-busy={!!tutor.pending}
    title={wrong ? t(STATUS_KEY[status]) : undefined} data-testid={composer ? 'composer-model' : 'model-switcher'}
    data-status={status} onclick={() => void openMenu()}
    onkeydown={(e) => { if (e.key === 'ArrowUp' || e.key === 'ArrowDown') { e.preventDefault(); void openMenu() } }}>
    {#if active}
      <ProviderMark kind={active.kind} label={active.label} />
    {:else}
      <Icon name="circuit-board" />
    {/if}
    <span class="name">{name}</span>
    {#if level}<span class="level">{level}</span>{/if}
    {#if status === 'checking'}
      <span class="checking" aria-hidden="true"></span>
    {:else if wrong}
      <span class="sign" aria-hidden="true"><Icon name="circle-alert" /></span>
    {/if}
    {#if composer}<Icon name="chevron-down" class="chev" />{/if}
  </button>

  {#if open}
    <!-- Escape reaches the dialog as `cancel` wherever the focus is; the click is for the backdrop. -->
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <dialog bind:this={dialog} id={uid} aria-label={t('shell.model.menu')} class:plain={empty}
      oncancel={(e) => { e.preventDefault(); closeMenu() }}
      onpointerdown={(e) => (outside = e.target === dialog)}
      onclick={(e) => { if (outside && e.target === dialog) closeMenu() }}>
      {#if empty}
        <div class="note">
          <div class="words">
            <p>{t(web ? 'shell.model.web' : !tutor.ready ? 'settings.home.loading' : !tutor.config ? 'settings.home.modelFailed' : 'shell.model.localDetail')}</p>
            <IconButton icon="x" size="sm" label={t('common.sheet.close')} tip={false} onclick={() => closeMenu()} />
          </div>
          {#if !web && tutor.ready}
            {#if !tutor.config}
              <Button variant="secondary" onclick={() => void retry()}>{t('action.retry')}</Button>
            {/if}
            <Button data-testid="model-manage" onclick={manage}>{t('shell.model.connect')}</Button>
          {/if}
        </div>
      {:else}
        <ModelPicker onclose={closeMenu} onmanage={manage} />
      {/if}
    </dialog>
  {/if}
</div>

<style>
  .switcher {
    position: relative;
    flex: 1;
    min-width: 0;
  }
  .switcher.composer {
    flex: 0 1 auto;
    max-width: 260px;
  }
  .trigger {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    min-width: 0;
    min-height: max(34px, var(--hit));
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-strong);
    font-size: var(--text-nav);
    font-weight: var(--weight-medium);
    letter-spacing: var(--tracking-nav);
    text-align: left;
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      transform var(--dur-fast) var(--ease-out);
  }
  .composer .trigger {
    border-radius: var(--radius-pill);
  }
  .trigger[aria-expanded='true'] {
    background: var(--selected);
  }
  .trigger:active {
    transform: scale(0.98);
  }
  .trigger > :global(.icon) {
    flex: none;
    width: var(--icon);
    height: var(--icon);
  }
  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .level {
    flex: none;
    color: var(--text-muted);
    font-weight: var(--weight-regular);
    white-space: nowrap;
  }
  .sign {
    display: grid;
    flex: none;
    color: var(--warning);
  }
  .sign :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }
  .checking {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: var(--radius-pill);
    background: var(--text-muted);
    animation: pulse var(--dur-pulse) var(--ease-move) infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.25;
    }
  }
  .trigger > :global(.chev) {
    width: 12px;
    height: 12px;
    color: var(--text-muted);
    transition: transform var(--dur-fast) var(--ease-out);
  }
  .trigger[aria-expanded='true'] > :global(.chev) {
    transform: rotate(180deg);
  }

  dialog {
    position: fixed;
    inset: var(--top, auto) auto var(--bottom, 8px) var(--left, 8px);
    width: min(420px, 100vw - 16px);
    height: var(--height, 480px);
    max-width: none;
    max-height: none;
    margin: 0;
    padding: 0;
    overflow: hidden;
    border: 0;
    border-radius: var(--radius-2xl);
    background: var(--surface);
    box-shadow: var(--shadow-2);
    color: var(--text);
    font-size: var(--text-nav);
    transform-origin: var(--origin, bottom left);
    animation: open var(--dur-base) var(--ease-spring);
  }
  dialog.plain {
    width: min(320px, 100vw - 16px);
    height: auto;
  }
  dialog::backdrop {
    background: transparent;
  }
  @keyframes open {
    from {
      opacity: 0;
      transform: scale(0.95);
    }
  }
  .note {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3);
  }
  .words {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
  }
  p {
    flex: 1;
    margin: 0;
    padding: 2px var(--space-1);
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }

  @media (hover: hover) {
    .trigger:hover {
      background: var(--hover);
    }
  }
  @media (max-width: 649px) {
    dialog,
    dialog.plain {
      inset: auto 0 0 0;
      width: 100%;
      height: min(560px, 86dvh);
      padding-bottom: env(safe-area-inset-bottom);
      border-radius: var(--radius-2xl) var(--radius-2xl) 0 0;
      animation-name: rise;
    }
    dialog.plain {
      height: auto;
    }
    dialog::backdrop {
      background: var(--scrim);
    }
    @keyframes rise {
      from {
        opacity: 0;
        transform: translateY(24px);
      }
    }
  }
</style>

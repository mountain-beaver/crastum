<script lang="ts">
  // The active model in the sidebar footer with its upward popover: status dot, provider label
  // and a menu that switches the answering provider in one click. Keyboard follows PillMenu;
  // choosing returns focus to the trigger, and the menu says the status in words too.
  import { tick } from 'svelte'
  import { reasonOf } from '../lib/bridge/tutor'
  import { data } from '../lib/data/app.svelte'
  import { tutor } from '../lib/data/tutor.svelte'
  import { kindName, reasonLine } from '../lib/data/tutor-text'
  import { t } from '../lib/i18n'
  import { router } from '../lib/router/router.svelte'
  import { Icon, toast } from '../lib/ui'
  import { afterTransition } from '../lib/ui/motion'
  import { optionsOf, STATUS_KEY, type ModelOption } from './model-switcher'

  interface Props {
    /** Called after leaving for Settings: the drawer closes. */
    onnavigate: () => void
  }

  let { onnavigate }: Props = $props()

  const uid = $props.id()
  const web = $derived(data.host === 'web')
  const options = $derived(optionsOf(tutor.config, (p) => tutor.statusOf(p)))
  const active = $derived(tutor.active)
  const status = $derived(tutor.statusOf())
  const name = $derived(active?.label ?? t('shell.model.local'))
  const triggerLabel = $derived(t('shell.model.label', { name, status: t(STATUS_KEY[status]) }))

  let open = $state(false)
  // Stays true through the short exit so the popover can play its closing transition.
  let shown = $state(false)
  let busy = $state(false)
  let root: HTMLDivElement | undefined = $state()
  let button: HTMLButtonElement | undefined = $state()
  let popover: HTMLDivElement | undefined = $state()

  function entries(): HTMLElement[] {
    return popover ? [...popover.querySelectorAll<HTMLElement>('[role^="menuitem"]')] : []
  }

  async function show() {
    open = true
    shown = true
    await tick()
    if (!open) return
    const list = entries()
    const target = list.find((e) => e.getAttribute('aria-checked') === 'true') ?? list[0]
    ;(target ?? popover)?.focus()
  }

  async function hide(returnFocus = true) {
    open = false
    if (returnFocus) button?.focus()
    if (!shown) return
    await tick()
    if (open) return
    if (popover) await afterTransition(popover)
    if (!open) shown = false
  }

  function onbuttonkey(e: KeyboardEvent) {
    if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      e.preventDefault()
      void show()
    }
  }

  function onmenukey(e: KeyboardEvent) {
    const list = entries()
    const i = list.indexOf(document.activeElement as HTMLElement)
    const move = (j: number) => list[(j + list.length) % list.length]?.focus()
    if (e.key === 'ArrowDown') move(i + 1)
    else if (e.key === 'ArrowUp') move(i - 1)
    else if (e.key === 'Home') move(0)
    else if (e.key === 'End') move(list.length - 1)
    else if (e.key === 'Escape') hide()
    else if (e.key === 'Tab') return hide(false)
    else return
    e.preventDefault()
    e.stopPropagation()
  }

  async function activate(o: ModelOption) {
    busy = true
    try {
      await tutor.setActive(o.id)
      toast.show(t('shell.model.switched', { name: o.label }))
    } catch (e) {
      toast.show(reasonLine(reasonOf(e)), { tone: 'alert' })
    } finally {
      busy = false
    }
  }

  function choose(o: ModelOption) {
    if (busy) return
    hide()
    if (!o.active) void activate(o)
  }

  function manage() {
    hide()
    router.go('settings', 'models')
    onnavigate()
  }

  // A press anywhere else closes the menu (focus stays where the press put it).
  $effect(() => {
    if (!open) return
    const onpress = (e: PointerEvent) => {
      if (root && !root.contains(e.target as Node)) hide(false)
    }
    document.addEventListener('pointerdown', onpress, true)
    return () => document.removeEventListener('pointerdown', onpress, true)
  })
</script>

<div class="switcher" bind:this={root}>
  <button
    bind:this={button}
    type="button"
    class="trigger"
    aria-haspopup={web ? 'dialog' : 'menu'}
    aria-expanded={open}
    aria-controls={open ? `${uid}-menu` : undefined}
    aria-label={triggerLabel}
    data-testid="model-switcher"
    data-status={status}
    onclick={() => (open ? hide() : void show())}
    onkeydown={onbuttonkey}
  >
    <span class="dot" aria-hidden="true"></span>
    <span class="name">{name}</span>
    <Icon name="chevron-down" class="chev" />
  </button>

  {#if shown}
    <!-- The web demo has a note and nothing to choose: a small dialog. Otherwise a menu. -->
    <div
      class="menu"
      data-state={open ? 'open' : 'closing'}
      id="{uid}-menu"
      role={web ? 'dialog' : 'menu'}
      aria-label={t('shell.model.menu')}
      aria-describedby={web || options.length === 0 ? `${uid}-note` : undefined}
      inert={!open}
      aria-hidden={!open}
      tabindex="-1"
      bind:this={popover}
      onkeydown={onmenukey}
    >
      {#if web}
        <p class="web" id="{uid}-note">{t('shell.model.web')}</p>
      {:else if options.length === 0}
        <div class="plain" id="{uid}-note" role="none">
          <span class="label">{t('shell.model.local')}</span>
          <span class="detail">{t('shell.model.localDetail')}</span>
        </div>
      {:else}
        {#each options as o (o.id)}
          <button
            type="button"
            class="item"
            role="menuitemradio"
            aria-checked={o.active}
            tabindex="-1"
            data-testid="model-option"
            data-id={o.id}
            onclick={() => choose(o)}
          >
            <span class="check" aria-hidden="true">{#if o.active}<Icon name="check" />{/if}</span>
            <span class="body">
              <span class="label">{o.label}</span>
              <span class="detail">
                {t('settings.models.providerFact', {
                  kind: kindName(o.kind),
                  model: o.model || t('settings.models.defaultModel'),
                })}
              </span>
              {#if o.status === 'attention' || o.status === 'signIn' || o.status === 'failed'}
                <span class="warn">{t(STATUS_KEY[o.status])}</span>
              {/if}
            </span>
          </button>
        {/each}
      {/if}

      {#if !web}
        <div class="hairline" aria-hidden="true"></div>
        <button type="button" class="item manage" role="menuitem" tabindex="-1" data-testid="model-manage" onclick={manage}>
          <span class="check" aria-hidden="true"></span>
          <span class="body">
            <span class="label">{t('shell.model.manage')}</span>
          </span>
        </button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .switcher {
    position: relative;
    flex: 1;
    min-width: 0;
  }

  .trigger {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: 100%;
    min-width: 0;
    min-height: 34px;
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--fg-nav);
    font-size: var(--text-nav);
    letter-spacing: var(--tracking-nav);
    text-align: left;
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }

  .trigger[aria-expanded='true'] {
    background: var(--selected);
    color: var(--text);
  }

  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: var(--radius-pill);
    background: var(--text-muted);
  }

  .trigger[data-status='ready'] .dot {
    background: var(--success);
  }

  .trigger[data-status='attention'] .dot,
  .trigger[data-status='signIn'] .dot,
  .trigger[data-status='failed'] .dot {
    background: var(--warning);
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .trigger :global(.chev) {
    flex: none;
    width: 12px;
    height: 12px;
    color: var(--text-muted);
    transition: transform var(--dur-fast) var(--ease-out);
  }

  .trigger[aria-expanded='true'] :global(.chev) {
    transform: rotate(180deg);
  }

  .menu {
    position: absolute;
    bottom: calc(100% + var(--space-2));
    left: 0;
    z-index: var(--z-header);
    display: flex;
    flex-direction: column;
    width: calc(var(--sidebar-w) - 20px);
    max-height: min(60vh, 360px);
    padding: var(--space-1);
    overflow-y: auto;
    overscroll-behavior: contain;
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    box-shadow: var(--shadow-1);
    transform-origin: bottom left;
    opacity: 0;
    transform: scale(0.97);
    transition:
      opacity var(--fade-panel-exit) var(--ease-move),
      transform var(--dur-panel-exit) var(--ease-move);
  }

  .menu[data-state='open'] {
    opacity: 1;
    transform: none;
    animation: menu-in var(--dur-panel) var(--ease-spring);
    transition:
      opacity var(--fade-panel) var(--ease-spring),
      transform var(--dur-panel) var(--ease-spring);
  }

  :global(.sidebar.compact) .menu {
    width: calc(var(--drawer-w) - 20px);
  }

  @keyframes menu-in {
    from {
      opacity: 0;
      transform: scale(0.97);
    }
  }

  @keyframes menu-fade {
    from {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .menu {
      transform: none;
      transition: opacity var(--fade-panel-exit) var(--ease-move);
    }

    .menu[data-state='open'] {
      animation-name: menu-fade;
      animation-duration: var(--fade-panel);
      transition: opacity var(--fade-panel) var(--ease-out);
    }
  }

  .item {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
    width: 100%;
    min-height: var(--hit);
    padding: 6px var(--space-3) 6px var(--space-2);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text);
    font-size: var(--text-nav);
    text-align: left;
    cursor: pointer;
  }

  .item:focus-visible {
    outline-offset: -2px;
    background: var(--hover);
  }

  .check {
    display: grid;
    flex: none;
    width: var(--icon);
    height: 20px;
    place-items: center;
    color: var(--accent-text);
  }

  .check :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .body {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .label {
    font-size: var(--text-nav);
    line-height: 20px;
    overflow-wrap: anywhere;
  }

  .detail {
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: 1.4;
    overflow-wrap: anywhere;
  }

  .warn {
    color: var(--warning);
    font-size: var(--text-meta);
    line-height: 1.4;
  }

  .plain {
    display: flex;
    flex-direction: column;
    gap: 2px;
    /* Lines up with the labels of the rows below (their check column and gap). */
    padding: 6px var(--space-3) 6px calc(var(--icon) + 2 * var(--space-2));
    color: var(--text);
  }

  .web {
    margin: 0;
    padding: var(--space-2) var(--space-3);
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: 1.45;
  }

  .hairline {
    height: 0;
    margin: var(--space-1) var(--space-1);
    border-top: var(--border) solid var(--line);
  }

  @media (pointer: coarse) {
    .trigger {
      min-height: var(--hit);
    }
  }

  @media (hover: hover) {
    .trigger:hover {
      background: var(--hover);
      color: var(--text);
    }

    .item:hover {
      background: var(--hover);
    }
  }
</style>

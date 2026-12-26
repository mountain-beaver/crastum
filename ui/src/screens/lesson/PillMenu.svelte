<script lang="ts">
  // Labelled pill with a chevron that opens a small menu above it (composer + and mode;
  // Start mode). Keyboard: Enter, Space or ArrowUp/Down open it on the checked item; arrows,
  // Home and End move; Escape and Tab close it; focus returns to the pill. A press outside closes
  // it and returns focus to the pill as well.
  import { onDestroy, tick } from 'svelte'
  import Icon from '../../lib/icons/Icon.svelte'
  import type { IconName } from '../../lib/icons/icons'

  export interface MenuItem {
    id: string
    label: string
    /** One quiet line under the label. */
    detail?: string
    /** Radio items show a check when selected. */
    checked?: boolean
    /** Optional shortcut hint at the right edge of the row. */
    shortcut?: string
  }

  interface Props {
    icon?: IconName
    /** Visible text; icon-only pills show only the icon. */
    text?: string
    /** Accessible name of the pill (also names the menu). */
    label: string
    /** Overrides the pill's accessible name when it must read as one sentence with its value. */
    name?: string
    items: MenuItem[]
    /** `radio`: one of several (mode, model); `action`: commands (attach). */
    kind: 'radio' | 'action'
    onselect: (id: string) => void
    below?: boolean
    testid?: string
  }

  let { icon, text, label, name, items, kind, onselect, testid, below = false }: Props = $props()

  const uid = $props.id()
  let open = $state(false)
  /** Kept mounted during the quick close animation. */
  let rendered = $state(false)
  let closing = $state(false)
  let root: HTMLDivElement | undefined = $state()
  let button: HTMLButtonElement | undefined = $state()
  let menu: HTMLDivElement | undefined = $state()
  let closeTimer: ReturnType<typeof setTimeout> | undefined

  function entries(): HTMLElement[] {
    return menu ? [...menu.querySelectorAll<HTMLElement>('[role^="menuitem"]')] : []
  }

  /** Opens towards the side with room and keeps the menu inside the viewport. */
  let alignEnd = $state(false)

  function position() {
    if (!menu || !root) return
    // Measure from the pill's own left edge first: a leftover clamp would shrink the width.
    menu.style.removeProperty('left')
    const vw = document.documentElement.clientWidth
    const anchor = root.getBoundingClientRect()
    const width = menu.getBoundingClientRect().width
    const margin = 8
    alignEnd = anchor.left + width > vw - margin
    let left = alignEnd ? anchor.right - width : anchor.left
    left = Math.max(margin, Math.min(left, vw - margin - width))
    menu.style.left = `${left - anchor.left}px`
  }

  async function show(focus: 'checked' | 'first' | 'last' = 'checked') {
    clearTimeout(closeTimer)
    closing = false
    rendered = true
    alignEnd = false
    open = true
    await tick()
    position()
    const list = entries()
    const target =
      focus === 'last' ? list.at(-1) : focus === 'first' ? list[0] : (list.find((e) => e.getAttribute('aria-checked') === 'true') ?? list[0])
    ;(target ?? menu)?.focus()
  }

  function hide(returnFocus = true) {
    if (open) {
      open = false
      closing = true
      clearTimeout(closeTimer)
      // Fallback in case the animation event never arrives (reduced motion or a hidden tab).
      closeTimer = setTimeout(finishClose, 400)
    }
    if (returnFocus) button?.focus()
  }

  function finishClose() {
    clearTimeout(closeTimer)
    if (open) return
    closing = false
    rendered = false
  }

  function onmenuend(e: AnimationEvent) {
    if (closing && e.target === menu) finishClose()
  }

  /** Opens the menu and moves focus into it (the screen's "Switch model"). */
  export function openMenu() {
    void show('checked')
  }

  /** Closes the menu without moving focus (used when the thread changes under an open menu). */
  export function closeMenu(returnFocus = false) {
    hide(returnFocus)
  }

  onDestroy(() => clearTimeout(closeTimer))

  function choose(id: string) {
    hide()
    onselect(id)
  }

  function onbuttonkey(e: KeyboardEvent) {
    if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      e.preventDefault()
      void show(e.key === 'ArrowUp' ? 'last' : 'first')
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

  // A press anywhere else closes the menu and returns focus to the pill.
  $effect(() => {
    if (!open) return
    const onpress = (e: PointerEvent) => {
      if (root && !root.contains(e.target as Node)) hide()
    }
    document.addEventListener('pointerdown', onpress, true)
    return () => document.removeEventListener('pointerdown', onpress, true)
  })

  // Keep the menu inside the viewport while the window is resized.
  $effect(() => {
    if (!open) return
    const onresize = () => position()
    window.addEventListener('resize', onresize)
    return () => window.removeEventListener('resize', onresize)
  })
</script>

<div class="pill-menu" class:below bind:this={root}>
  <button
    bind:this={button}
    type="button"
    class="pill"
    class:icon-only={!text}
    aria-haspopup="menu"
    aria-expanded={open}
    aria-controls={open ? `${uid}-menu` : undefined}
    aria-label={name ?? (text ? undefined : label)}
    data-testid={testid}
    onclick={() => (open ? hide() : void show())}
    onkeydown={onbuttonkey}
  >
    {#if icon}<Icon name={icon} />{/if}
    {#if text}<span class="text">{#if !name && label !== text}<span class="sr-only">{label}: </span>{/if}{text}</span>{/if}
    <Icon name="chevron-down" class="chev" />
  </button>

  {#if rendered}
    <div
      class="menu"
      class:end={alignEnd}
      class:closing
      id="{uid}-menu"
      role="menu"
      aria-label={label}
      aria-hidden={closing ? 'true' : undefined}
      tabindex="-1"
      bind:this={menu}
      onkeydown={onmenukey}
      onanimationend={onmenuend}
    >
      {#each items as item (item.id)}
        <button
          type="button"
          class="item"
          data-testid={below ? item.id : undefined}
          role={kind === 'radio' ? 'menuitemradio' : 'menuitem'}
          aria-checked={kind === 'radio' ? !!item.checked : undefined}
          tabindex="-1"
          onclick={() => choose(item.id)}
        >
          {#if kind === 'radio'}<span class="check" aria-hidden="true">{#if item.checked}<Icon name="check" />{/if}</span>{/if}
          <span class="body">
            <span class="label">{item.label}</span>
            {#if item.detail}<span class="detail">{item.detail}</span>{/if}
          </span>
          {#if item.shortcut}<kbd class="shortcut">{item.shortcut}</kbd>{/if}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .pill-menu {
    position: relative;
    display: inline-flex;
    min-width: 0;
    max-width: 100%;
  }

  .pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    max-width: 100%;
    min-height: var(--hit);
    padding: 0 6px;
    border: var(--border) solid transparent;
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
    white-space: nowrap;
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      border-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out),
      transform var(--dur-fast) var(--ease-out);
  }

  .pill[data-testid="composer-add"] :global(.chev) { display: none; }

  .pill.icon-only {
    justify-content: center;
    min-width: var(--hit);
    padding: 0 7px 0 8px;
  }

  .pill:not(:disabled):active {
    transform: scale(0.98);
  }

  .pill :global(.icon) {
    flex: none;
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .pill :global(.chev) {
    flex: none;
    width: 12px;
    height: 12px;
    color: var(--text-muted);
  }

  .text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .pill[aria-expanded='true'] {
    border-color: var(--control-border);
    background: var(--selected);
    color: var(--text);
  }

  .menu {
    position: absolute;
    bottom: calc(100% + 6px);
    left: 0;
    z-index: var(--z-header);
    display: flex;
    flex-direction: column;
    width: max-content;
    min-width: 220px;
    max-width: min(300px, calc(100vw - 32px));
    max-height: min(60vh, 360px);
    padding: var(--space-1);
    overflow-y: auto;
    overscroll-behavior: contain;
    border: var(--border) solid var(--line);
    border-radius: var(--radius-lg);
    background: var(--surface-raised);
    box-shadow: var(--shadow-1);
    transform-origin: bottom left;
    animation: menu-in var(--dur-panel) var(--ease-spring) both;
  }

  .below .menu {
    top: calc(100% + 6px);
    bottom: auto;
    transform-origin: top right;
  }
  .below .pill { min-width: var(--hit); justify-content: center; padding: 0; }
  .below .pill :global(.chev) { display: none; }

  .menu.end {
    transform-origin: bottom right;
  }

  .menu.closing {
    pointer-events: none;
    animation: menu-out var(--dur-panel-exit) var(--ease-out) both;
  }

  @keyframes menu-in {
    from {
      opacity: 0;
      transform: scale(0.97);
    }
  }

  @keyframes menu-out {
    to {
      opacity: 0;
      transform: scale(0.97);
    }
  }

  /* Reduced motion: a short fade only (D-50). */
  @keyframes menu-fade-in {
    from {
      opacity: 0;
    }
  }

  @keyframes menu-fade-out {
    to {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .menu {
      animation-name: menu-fade-in;
      animation-duration: var(--fade-panel);
    }

    .menu.closing {
      animation-name: menu-fade-out;
      animation-duration: var(--fade-panel-exit);
    }
  }

  .item {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
    min-height: var(--hit);
    padding: 6px var(--space-3);
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text);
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

  .shortcut {
    flex: none;
    align-self: center;
    margin-left: auto;
    padding-left: var(--space-3);
    color: var(--text-muted);
    font-family: var(--font-sans);
    font-size: var(--text-tiny);
    white-space: nowrap;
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

  @media (pointer: coarse) {
    .pill {
      height: var(--hit);
      padding: 0 10px 0 12px;
      font-size: var(--text-nav);
    }

    .pill.icon-only {
      min-width: var(--hit);
      padding: 0 10px 0 12px;
    }
  }

  @media (hover: hover) {
    .pill:hover {
      border-color: var(--control-border);
      background: var(--hover);
      color: var(--text);
    }

    .item:hover {
      background: var(--hover);
    }
  }
</style>

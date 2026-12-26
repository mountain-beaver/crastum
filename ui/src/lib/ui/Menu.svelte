<script lang="ts">
  import { onMount } from 'svelte'

  interface Props {
    anchor: HTMLButtonElement
    label: string
    /** Show the label above the items: they answer it. */
    asks?: boolean
    focus?: 'first' | 'last'
    items: { label: string; id: string; danger?: boolean; run: () => void }[]
    onclose: (returnFocus: boolean) => void
  }

  let { anchor, label, asks = false, items, focus = 'first', onclose }: Props = $props()

  const uid = $props.id()
  let menu: HTMLDivElement | undefined = $state()
  let left = $state(0)
  let top = $state(0)
  let placed = $state(false)

  function entries(): HTMLElement[] {
    return menu ? [...menu.querySelectorAll<HTMLElement>('[role="menuitem"]')] : []
  }

  /** Nearest ancestor that makes fixed children position against it instead of the window. */
  function containingBlock(el: HTMLElement): HTMLElement | null {
    for (let p = el.parentElement; p; p = p.parentElement) {
      const s = getComputedStyle(p)
      if (
        s.transform !== 'none' ||
        s.perspective !== 'none' ||
        s.filter !== 'none' ||
        s.backdropFilter !== 'none' ||
        s.contain.includes('paint') ||
        s.contain.includes('layout') ||
        s.willChange.includes('transform')
      )
        return p
    }
    return null
  }

  function place() {
    if (!menu) return
    const rect = anchor.getBoundingClientRect()
    const mw = menu.offsetWidth
    const mh = menu.offsetHeight
    const vw = document.documentElement.clientWidth
    const vh = document.documentElement.clientHeight
    const gap = 4
    const margin = 8
    const block = containingBlock(anchor)
    const box = block?.getBoundingClientRect()
    const originX = box && block ? box.left + block.clientLeft : 0
    const originY = box && block ? box.top + block.clientTop : 0
    let x = rect.right - mw
    x = Math.max(margin, Math.min(x, vw - margin - mw))
    let y = rect.bottom + gap
    if (y + mh > vh - margin) y = rect.top - gap - mh
    y = Math.max(margin, Math.min(y, vh - margin - mh))
    left = Math.round(x - originX)
    top = Math.round(y - originY)
    placed = true
  }

  function hide(returnFocus: boolean) {
    onclose(returnFocus)
  }

  function onmenukey(e: KeyboardEvent) {
    const list = entries()
    const i = list.indexOf(document.activeElement as HTMLElement)
    const move = (j: number) => list[(j + list.length) % list.length]?.focus()
    if (e.key === 'ArrowDown') move(i + 1)
    else if (e.key === 'ArrowUp') move(i - 1)
    else if (e.key === 'Home') move(0)
    else if (e.key === 'End') move(list.length - 1)
    else if (e.key === 'Escape') hide(true)
    else if (e.key === 'Tab') return hide(false)
    else return
    e.preventDefault()
    e.stopPropagation()
  }

  onMount(() => {
    place()
    const list = entries()
    const target = focus === 'last' ? list.at(-1) : list[0]
    target?.focus()
    const onpress = (e: PointerEvent) => {
      const node = e.target as Node
      if (menu?.contains(node) || anchor.contains(node)) return
      hide(false)
    }
    const onview = (e: Event) => { if (e.target !== menu) hide(false) }
    document.addEventListener('pointerdown', onpress, true)
    window.addEventListener('resize', onview)
    window.addEventListener('scroll', onview, true)
    return () => {
      document.removeEventListener('pointerdown', onpress, true)
      window.removeEventListener('resize', onview)
      window.removeEventListener('scroll', onview, true)
    }
  })
</script>

<div
  class="menu"
  class:placed
  id="{uid}-menu"
  role="menu"
  aria-label={label}
  tabindex="-1"
  style:left="{left}px"
  style:top="{top}px"
  bind:this={menu}
  onkeydown={onmenukey}
>
  {#if asks}<p class="asks" aria-hidden="true">{label}</p>{/if}
  {#each items as item (item.id)}
    <button type="button" class="item" class:danger={item.danger} role="menuitem" tabindex="-1"
      data-testid={item.id} onclick={item.run}>{item.label}</button>
  {/each}
</div>

<style>
  .menu {
    position: fixed;
    z-index: var(--z-header);
    display: flex;
    flex-direction: column;
    width: max-content;
    min-width: min(190px, 90vw);
    max-height: min(520px, calc(100dvh - 16px));
    overflow-y: auto;
    overscroll-behavior: contain;
    max-width: min(240px, calc(100vw - 16px));
    padding: var(--space-1);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-1);
    opacity: 0;
  }

  .menu.placed {
    opacity: 1;
    animation: menu-in var(--fade-fast) var(--ease-out);
  }

  @keyframes menu-in {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }

  @keyframes menu-fade {
    from {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .menu.placed {
      animation-name: menu-fade;
    }
  }

  .item {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: var(--hit);
    padding: 0 var(--space-3);
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text);
    font-size: var(--text-nav);
    text-align: left;
    overflow-wrap: anywhere;
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }

  .item.danger {
    color: var(--danger);
  }

  .item:focus-visible {
    outline-offset: -2px;
    background: var(--hover);
  }

  @media (hover: hover) {
    .item:hover {
      background: var(--hover);
    }
  }

  .asks {
    padding: var(--space-2) var(--space-3) var(--space-1);
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
    text-align: left;
  }
</style>

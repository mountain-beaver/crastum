<script lang="ts">
  // Action menu for one of the learner's topics: Rename, Pin or Unpin, Delete.
  // Keyboard follows PillMenu (arrows, Home, End; Escape closes and returns focus to the trigger;
  // Tab and an outside press close it). Positioned fixed beside its trigger: the sidebar transform
  // is its containing block, so coordinates are relative to that block; it flips up when there is
  // no room below, stays inside the window, and closes on scroll or resize.
  import { onMount } from 'svelte'
  import { t } from '../lib/i18n'

  interface Props {
    /** The button that opened the menu; coordinates and focus return come from it. */
    anchor: HTMLButtonElement
    /** Title of the topic, announced in the menu's label. */
    title: string
    pinned: boolean
    /** Which item takes focus when the menu opens. */
    focus?: 'first' | 'last'
    onrename: () => void
    onpin: () => void
    ondelete: () => void
    /** Closes the menu; `returnFocus` is true for Escape and chosen actions. */
    onclose: (returnFocus: boolean) => void
  }

  let { anchor, title, pinned, focus = 'first', onrename, onpin, ondelete, onclose }: Props = $props()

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
    const move = (j: number) => list[(j + list.length) % list.length]?.focus({ preventScroll: true })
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
    target?.focus({ preventScroll: true })
    const onpress = (e: PointerEvent) => {
      const node = e.target as Node
      if (menu?.contains(node) || anchor.contains(node)) return
      hide(false)
    }
    const onview = () => hide(false)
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
  aria-label={t('shell.topic.actions', { title })}
  tabindex="-1"
  style:left="{left}px"
  style:top="{top}px"
  bind:this={menu}
  onkeydown={onmenukey}
>
  <button type="button" class="item" role="menuitem" tabindex="-1" data-testid="topic-rename" onclick={onrename}>
    {t('shell.topic.rename')}
  </button>
  <button type="button" class="item" role="menuitem" tabindex="-1" data-testid="topic-pin" onclick={onpin}>
    {pinned ? t('shell.topic.unpin') : t('shell.topic.pin')}
  </button>
  <button
    type="button"
    class="item danger"
    role="menuitem"
    tabindex="-1"
    data-testid="topic-delete"
    onclick={ondelete}
  >
    {t('shell.topic.delete')}
  </button>
</div>

<style>
  .menu {
    position: fixed;
    z-index: var(--z-header);
    display: flex;
    flex-direction: column;
    width: max-content;
    min-width: 168px;
    max-width: min(240px, calc(100vw - 16px));
    padding: var(--space-1);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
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
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text);
    font-size: var(--text-nav);
    text-align: left;
    white-space: nowrap;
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
</style>

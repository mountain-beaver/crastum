<script lang="ts">
  // Group tabs for narrow screens (M7). Five text tabs do not fit in 288 px, and a strip that
  // scrolls sideways hides groups. Here the groups are five equal icon tabs that always fit;
  // the selected group's name and skill count are written out in a heading below them.
  // Same tab semantics as the Tabs primitive: tablist, arrows/Home/End, one tab stop.
  import type { Snippet } from 'svelte'
  import Icon from '../../lib/icons/Icon.svelte'
  import type { IconName } from '../../lib/icons/icons'
  import { tooltip } from '../../lib/ui'

  interface Tab {
    id: string
    label: string
    icon: IconName
  }

  interface Props {
    tabs: Tab[]
    selected: string
    label: string
    idPrefix: string
    onselect: (id: string) => void
    /** Heading under the tabs: group name and count. */
    heading: string
    children: Snippet
  }

  let { tabs, selected, label, idPrefix, onselect, heading, children }: Props = $props()
  let buttons: HTMLButtonElement[] = $state([])

  function choose(id: string, focus: boolean) {
    if (id !== selected) onselect(id)
    if (focus) buttons[tabs.findIndex((t) => t.id === id)]?.focus()
  }

  function onkeydown(e: KeyboardEvent, i: number) {
    const last = tabs.length - 1
    const next =
      e.key === 'ArrowRight' ? (i === last ? 0 : i + 1) : e.key === 'ArrowLeft' ? (i === 0 ? last : i - 1) : e.key === 'Home' ? 0 : e.key === 'End' ? last : -1
    if (next < 0) return
    e.preventDefault()
    choose(tabs[next].id, true)
  }
</script>

<div class="group-tabs" data-testid="group-tabs">
  <div class="list" role="tablist" aria-label={label}>
    {#each tabs as tab, i (tab.id)}
      {@const on = tab.id === selected}
      <button
        bind:this={buttons[i]}
        type="button"
        role="tab"
        id="{idPrefix}-tab-{tab.id}"
        aria-selected={on}
        aria-controls="{idPrefix}-panel"
        aria-label={tab.label}
        tabindex={on ? 0 : -1}
        class:on
        onclick={() => choose(tab.id, false)}
        onkeydown={(e) => onkeydown(e, i)}
        {@attach tooltip(tab.label)}
      >
        <Icon name={tab.icon} />
      </button>
    {/each}
  </div>
  <div class="panel" role="tabpanel" id="{idPrefix}-panel" aria-labelledby="{idPrefix}-tab-{selected}">
    <h2 class="heading">{heading}</h2>
    {@render children()}
  </div>
</div>

<style>
  .list {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 2px;
    padding: 2px;
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
  }

  button {
    display: grid;
    place-items: center;
    min-height: 40px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }

  button :global(.icon) {
    width: 18px;
    height: 18px;
  }

  /* Selected: filled surface and full-strength icon, as in Segmented. */
  .on {
    background: var(--selected);
    color: var(--text);
  }

  .heading {
    margin: var(--space-5) 0 var(--space-1);
    padding: 0 var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  @media (pointer: coarse) {
    button {
      min-height: var(--hit);
    }
  }

  @media (hover: hover) {
    button:not(.on):hover {
      background: var(--hover);
      color: var(--text);
    }
  }
</style>

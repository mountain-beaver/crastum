<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from '../icons/Icon.svelte'
  import type { IconName } from '../icons/icons'
  import { t } from '../i18n'
  import Tag from './Tag.svelte'

  interface Props {
    title: string
    /** One line of fact (D-54): "Week 2 · 2 of 5 steps". */
    fact?: string
    icon?: IconName
    /** Tile tone behind the icon. */
    tone?: 'neutral' | 'accent' | 'success' | 'warning'
    /** Thin progress bar 0..1 where progress exists. */
    progress?: number
    tag?: { label: string; tone?: 'neutral' | 'current' | 'success' | 'warning' }
    /** Makes the whole row one button (title is its name). Right-slot controls stay separate. */
    onclick?: () => void
    /** Shows a chevron (rows that open something). Defaults to true when `onclick` is set. */
    chevron?: boolean
    /** Right slot: Switch, Button or other control. */
    right?: Snippet
    /** Emphasised title (the current item of a list). */
    current?: boolean
  }

  let { title, fact, icon, tone = 'neutral', progress, tag, onclick, chevron, right, current = false }: Props = $props()
  const uid = $props.id()
  const showChevron = $derived(chevron ?? !!onclick)
  const pct = $derived(progress == null ? null : Math.round(Math.min(1, Math.max(0, progress)) * 100))
</script>

<div class="row" class:interactive={!!onclick} class:current>
  {#if onclick}
    <!-- One target for the whole row (M23); named by the title, described by the fact line. -->
    <button
      type="button"
      class="cover"
      aria-labelledby="{uid}-title"
      aria-describedby={[fact ? `${uid}-fact` : '', tag ? `${uid}-tag` : ''].filter(Boolean).join(' ') || undefined}
      {onclick}
    ></button>
  {/if}
  {#if icon}
    <span class="tile {tone}" aria-hidden="true"><Icon name={icon} /></span>
  {/if}
  <div class="body">
    <span class="title" id="{uid}-title">{title}</span>
    {#if fact}<span class="fact" id="{uid}-fact">{fact}</span>{/if}
    {#if pct != null}
      <span
        class="bar"
        role="progressbar"
        aria-labelledby="{uid}-title"
        aria-valuemin="0"
        aria-valuemax="100"
        aria-valuenow={pct}
        aria-valuetext={t('common.progress', { percent: pct })}
      >
        <span class="fill" style:transform="scaleX({pct / 100})"></span>
      </span>
    {/if}
  </div>
  {#if tag || right || showChevron}
    <div class="right">
      {#if tag}<span id="{uid}-tag"><Tag tone={tag.tone}>{tag.label}</Tag></span>{/if}
      {#if right}{@render right()}{/if}
      {#if showChevron}<span class="chevron" aria-hidden="true"><Icon name="chevron-right" /></span>{/if}
    </div>
  {/if}
</div>

<style>
  .row {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: 56px;
    padding: var(--space-2) var(--space-3) var(--space-2) var(--space-2);
    border-bottom: var(--border) solid var(--hairline);
    border-radius: 0;
    transition: background-color var(--dur-fast) var(--ease-out);
  }

  .tile {
    display: grid;
    place-items: center;
    flex: none;
    width: 36px;
    height: 36px;
    border-radius: var(--radius-md);
    background: var(--surface);
    color: var(--text-muted);
  }

  .tile.accent {
    background: var(--accent-soft);
    color: var(--accent-text);
  }

  .tile.success {
    background: var(--tag-success-bg);
    color: var(--success);
  }

  .tile.warning {
    background: var(--tag-warning-bg);
    color: var(--warning);
  }

  .body {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .title {
    min-width: 0;
    overflow: hidden;
    color: var(--text);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .cover {
    position: absolute;
    inset: 0;
    width: 100%;
    padding: 0;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    cursor: pointer;
  }

  .cover:focus-visible {
    outline-offset: -2px;
  }

  .body,
  .tile {
    pointer-events: none;
  }

  .fact {
    min-width: 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
    overflow-wrap: anywhere;
  }

  .bar {
    display: block;
    width: min(100%, 220px);
    height: 3px;
    margin-top: 4px;
    overflow: hidden;
    border-radius: var(--radius-pill);
    background: var(--progress-track);
  }

  .fill {
    display: block;
    height: 100%;
    background: var(--accent);
    transform-origin: left center;
    transition: transform var(--dur-panel) var(--ease-out);
  }

  /* The tag wrapper adds no box of its own. */
  .right > span[id$='-tag'] {
    display: contents;
  }

  /* Above the cover button, but only real controls catch the pointer: a click on the tag or
     chevron still reaches the row. */
  .right {
    position: relative;
    z-index: 1;
    pointer-events: none;
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-2);
  }

  .right :global(:is(button, a, input, select, label, [role='switch'], [tabindex])) {
    pointer-events: auto;
  }

  .chevron {
    color: var(--text-muted);
  }

  .chevron :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .current .title {
    color: var(--text-strong);
  }

  @media (pointer: coarse), (max-width: 649px) {
    .row {
      min-height: 64px;
    }
  }

  @media (hover: hover) {
    .row.interactive:hover {
      background: var(--hover);
    }
  }
</style>

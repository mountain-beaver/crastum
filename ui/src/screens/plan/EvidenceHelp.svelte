<script lang="ts">
  // What the squares mean, on demand: there is no permanent legend.
  import { t } from '../../lib/i18n'
  import { IconButton } from '../../lib/ui'
  import { CATEGORIES, categoryName } from './map.svelte'
  import Mark from './Mark.svelte'

  const uid = $props.id()
  let button: HTMLButtonElement | undefined = $state()
  let popover: HTMLDivElement | undefined = $state()

  /** Under the button, kept inside the window. */
  function place(e: ToggleEvent) {
    if (e.newState !== 'open' || !button || !popover) return
    const r = button.getBoundingClientRect()
    const width = Math.min(320, innerWidth - 16)
    popover.style.setProperty('width', `${width}px`)
    popover.style.setProperty('left', `${Math.max(8, Math.min(r.right - width, innerWidth - width - 8))}px`)
    popover.style.setProperty('top', `${r.bottom + 6}px`)
    popover.style.setProperty('max-height', `${Math.max(120, innerHeight - r.bottom - 14)}px`)
  }
</script>

<IconButton bind:element={button} icon="circle-help" label={t('plan.help.button')} popovertarget="{uid}-help" data-testid="evidence-help" />
<div
  id="{uid}-help"
  class="help"
  popover="auto"
  role="dialog"
  tabindex="-1"
  aria-labelledby="{uid}-title"
  data-testid="map-legend"
  bind:this={popover}
  onbeforetoggle={place}
  ontoggle={(e) => e.newState === 'open' && popover?.focus({ preventScroll: true })}
>
  <h2 id="{uid}-title">{t('plan.help.title')}</h2>
  <ul>
    {#each CATEGORIES as c (c)}
      <li data-category={c}>
        <Mark category={c} />
        <span><span class="name">{categoryName(c)}</span><span class="line">{t(`plan.map.catLine.${c}`)}</span></span>
      </li>
    {/each}
  </ul>
  <p class="line">{t('plan.help.fading')}</p>
</div>

<style>
  .help {
    position: fixed;
    inset: auto;
    margin: 0;
    padding: var(--space-4);
    overflow: auto;
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface-raised);
    color: var(--text);
    box-shadow: var(--shadow-2);
  }

  h2 {
    margin-bottom: var(--space-3);
    font-size: var(--text-small);
    font-weight: var(--weight-semibold);
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    margin: 0 0 var(--space-3);
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
  }

  .name,
  .line {
    display: block;
  }

  .name {
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
    line-height: var(--leading-tight);
  }

  .line {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }
</style>

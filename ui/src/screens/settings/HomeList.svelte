<script lang="ts">
  // The narrow window's way into Settings: the five sections, each with one line of real state.
  import { version } from '../../../package.json'
  import { data } from '../../lib/data/app.svelte'
  import { sync } from '../../lib/data/sync.svelte'
  import { tutor } from '../../lib/data/tutor.svelte'
  import { updates } from '../../lib/data/updates.svelte'
  import { locale, t } from '../../lib/i18n'
  import { theme } from '../../lib/theme/theme.svelte'
  import { Icon } from '../../lib/ui'
  import { facts } from './facts.svelte'
  import { openSection } from './page'
  import { prefs } from './prefs.svelte'
  import { SECTIONS, type SectionId } from './sections'
  import StatusDot from './StatusDot.svelte'
  import { storage } from './storage.svelte'
  import { aboutLine, appearanceLine, dataHomeLine, markLabel, modelHomeLine, modelMark, syncMark } from './summary'

  const web = $derived(data.host === 'web')
  const problem = $derived(data.failure?.title ?? (storage.status === 'saved' ? null : t('settings.data.statusFailed')))

  const lines: Record<SectionId, string> = $derived({
    models: modelHomeLine({ web, ready: tutor.ready, config: tutor.config }, tutor.active, tutor.statusOf()),
    interface: appearanceLine(theme.preference, locale.current, prefs.mode),
    data: dataHomeLine({
      web,
      problem,
      inventory: facts.inventory,
      sync: sync.status,
      syncConfig: sync.config,
      syncFailed: facts.syncFailed,
      now: data.now,
    }),
    privacy: aboutLine(version, web, updates.on),
    advanced: t('settings.home.advanced'),
  })
  const marks = $derived({
    models: modelMark(tutor.statusOf()),
    data: syncMark(sync.status, !!problem || facts.syncFailed),
  })
</script>

<nav aria-label={t('settings.tabs')}>
  <ul class="group-box">
    {#each SECTIONS as s (s.id)}
      {@const mark = s.id === 'models' || s.id === 'data' ? marks[s.id] : null}
      <li>
        <button type="button" data-testid="settings-home-{s.id}" onclick={() => void openSection(s.id)}>
          <span class="icon-box" aria-hidden="true"><Icon name={s.icon} /></span>
          <span class="text">
            <span class="name">{t(s.title)}</span>
            <span class="state">
              {#if mark}<StatusDot tone={mark} label={markLabel(mark, s.id === 'data' ? 'data' : 'models')} />{/if}
              <span>{lines[s.id]}</span>
            </span>
          </span>
          <span class="go" aria-hidden="true"><Icon name="chevron-right" /></span>
        </button>
      </li>
    {/each}
  </ul>
</nav>

<style>
  button {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    width: 100%;
    min-height: 60px;
    padding: var(--space-3) var(--space-4);
    border: 0;
    border-radius: inherit;
    background: transparent;
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition: background-color var(--dur-fast) var(--ease-out);
  }

  button:focus-visible {
    outline-offset: -2px;
  }

  .icon-box,
  .go {
    display: grid;
    flex: none;
    color: var(--text-muted);
  }

  .text {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .name {
    color: var(--text-strong);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
  }

  .state {
    display: flex;
    align-items: baseline;
    gap: 6px;
    color: var(--text-muted);
    font-size: 12.5px;
    line-height: 1.45;
  }

  .state :global(.dot) {
    transform: translateY(-1px);
  }

  .state span {
    min-width: 0;
  }

  @media (hover: hover) {
    button:hover {
      background: var(--hover);
    }
  }
</style>

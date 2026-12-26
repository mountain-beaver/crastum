<script lang="ts">
  // The test of a folder: the days left, what already holds and the way to prepare.
  import type { SkillRow } from '../../lib/bridge/places'
  import { locale, t, tn } from '../../lib/i18n'
  import { Button } from '../../lib/ui'
  import { HOLDS } from './place-view'

  let { date, days, skills, onprepare }: {
    date: string
    days: number
    skills: SkillRow[]
    /** Absent while there is nothing to prepare. */
    onprepare?: () => void
  } = $props()

  // The day is a calendar day: read and written in UTC so no time zone shifts it.
  const day = $derived(new Intl.DateTimeFormat(locale.tag, { day: 'numeric', month: 'long', timeZone: 'UTC' }).format(Date.parse(date)))
  const holds = $derived(skills.map((s) => s.firm >= HOLDS))
  const held = $derived(holds.filter(Boolean).length)
</script>

<section class="exam" data-testid="exam-card">
  {#if days > 0}
    <p class="count"><b>{days}</b><span>{tn('shell.place.daysWord', days)}</span></p>
  {/if}
  <div class="text">
    <h2>{days > 0 ? t('shell.place.until', { date: day }) : t('shell.place.testToday')}</h2>
    {#if skills.length}
      <!-- The line goes on to say that the rest come back: with no rest it is not shown. -->
      {#if held < skills.length}<p>{t('shell.place.testText', { held, total: skills.length })}</p>{/if}
      <span class="segments" aria-hidden="true">{#each holds as on}<i class:on></i>{/each}</span>
    {/if}
  </div>
  {#if onprepare}
    <Button variant="primary" class="prepare" data-testid="place-prepare" onclick={onprepare}>{t('shell.place.prepare')}</Button>
  {/if}
</section>

<style>
  .exam { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-4); padding: var(--space-4); border-radius: var(--radius-lg); background: var(--subject-layer); }
  .count { display: grid; justify-items: center; color: var(--subject); }
  .count b { font-size: 2.25rem; line-height: 1; font-variant-numeric: tabular-nums; }
  .count span { font-size: var(--text-meta); }
  .text { flex: 1 1 12rem; min-width: 0; }
  h2 { font-size: var(--text-nav); color: var(--text-strong); }
  .text p { color: var(--text-muted); font-size: var(--text-meta); }
  .segments { display: flex; flex-wrap: wrap; gap: 4px; max-width: 26rem; margin-top: var(--space-2); }
  .segments i { flex: 1 1 0; min-width: 6px; height: 4px; border-radius: 2px; background: var(--subject-soft); }
  .segments i.on { background: var(--subject); }
  .exam :global(.prepare) { background: var(--subject); color: var(--bg); }
  @media (hover: hover) { .exam :global(.prepare:hover:not(:disabled)) { background: var(--subject); filter: brightness(.92); } }
  @media (max-width: 480px) { .exam :global(.prepare) { flex-basis: 100%; } }
</style>

<script lang="ts">
  import type { Scope } from '../../lib/bridge/places'
  import { data } from '../../lib/data/app.svelte'
  import { daysLeft, places } from '../../lib/data/places.svelte'
  import { dueText } from '../../lib/format'
  import { formatDate, t, tn } from '../../lib/i18n'
  import { Button, Icon } from '../../lib/ui'
  import { stripMarks } from '../../lib/ui/meaning'
  import { PLACE_ICON } from '../../shell/place-icons'
  import { bySubject, calendarDays, duration } from './schedule'

  let { count, onbegin }: { count: number; onbegin: (scope?: Scope, ahead?: boolean) => void } = $props()
  let calendar = $state(false)
  const now = $derived(new Date(data.now))
  const skills = $derived([...places.skills].sort((a,b) => a.due_utc - b.due_utc))
  const groups = $derived(bySubject(skills))
  const days = $derived(calendarDays(skills, now))
  const peak = $derived(Math.max(5, ...days.map(d => d.rows.length)))
  const folders = $derived(places.folders.map(folder => {
    const rows = skills.filter(row => row.folder_id === folder.id)
    const days = daysLeft(folder.test_date, data.now)
    const date = days === null || days < 0 ? '' : days === 0 ? t('practice.pick.today') : tn('practice.pick.test', days)
    const holds = t('practice.pick.hold', { n: rows.filter(row => row.firm >= 3).length, total: rows.length })
    return { folder, rows, days, fact: [date, holds].filter(Boolean).join(', '), due: rows.filter(row => row.due).length, ready: rows.some(row => row.ready) }
  }).filter(f => f.rows.length).sort((a,b) => (a.days ?? Infinity) - (b.days ?? Infinity)))
</script>

<div class="title">
  <h2 tabindex="-1">{t(calendar ? 'practice.pick.upcoming' : count ? 'practice.pick.title' : 'practice.pick.later')}</h2>
  {#if skills.length}
    <Button variant="ghost" icon={calendar ? 'chevron-left' : 'calendar-days'} onclick={() => calendar = !calendar}>
      {t(calendar ? 'practice.back' : 'practice.pick.calendar')}
    </Button>
  {/if}
</div>
{#if calendar}
  <div class="chart">
    {#each days as d, i}
      <div class="day" title={tn('practice.pick.count', d.rows.length)}>
        <span class="sr-only">{tn('practice.pick.count', d.rows.length)}</span>
        <div class="stack" aria-hidden="true">
          {#each bySubject(d.rows) as g}
            <i data-place={g.subject} style:height={100 * g.rows.length / peak + '%'}></i>
          {/each}
        </div>
        <small>{i ? formatDate(d.day, { weekday: 'short' }) : t('shell.place.today')}</small>
        {formatDate(d.day, { day: 'numeric' })}
      </div>
    {/each}
  </div>
  <div class="legend">
    {#each groups as g}
      <small data-place={g.subject}><i></i>{t(`shell.place.${g.subject}`)}</small>
    {/each}
  </div>
  <h3>{t('practice.pick.soon')}</h3>
  <div class="list">
    {#each skills as row}
      <div class="row" data-place={row.subject}>
        <Icon name={PLACE_ICON[row.subject]} />
        <span>{stripMarks(row.title)}</span>
        <small>{row.due ? t('shell.place.today') : dueText(new Date(row.due_utc), now)}</small>
      </div>
    {/each}
  </div>
{:else}
  {#if count}
    <button class="all" type="button" data-testid="review-start" onclick={() => onbegin()}>
      <span><strong>{t('practice.pick.all')}</strong>
        <small>{tn('practice.pick.count', count)}, {duration(count)}</small>
      </span>
      <span class="bar" aria-hidden="true">
        {#each groups.filter(g => g.due.length) as g}
          <i data-place={g.subject} style:flex={g.due.length}></i>
        {:else}
          <i style:flex="1"></i>
        {/each}
      </span>
      <span class="start">{t('practice.pick.start')}</span>
    </button>
  {/if}
  {#if groups.length}
    <h3>{t('practice.pick.subjects')}</h3>
    <div class="subjects">
      {#each groups as g}
        <button class="subject" type="button" data-place={g.subject} disabled={!g.due.length}
          onclick={() => onbegin({ kind: 'subject', subject: g.subject })}>
          <span class="number"><Icon name={PLACE_ICON[g.subject]} />{g.due.length || ''}</span>
          <strong>{t(`shell.place.${g.subject}`)}</strong>
          <small class="names">{(g.due.length ? g.due : g.rows).slice(0,3).map(row => stripMarks(row.title)).join(' · ')}</small>
          <small class="time">{g.due.length ? duration(g.due.length) : dueText(new Date(g.rows[0].due_utc), now)}</small>
        </button>
      {/each}
    </div>
  {/if}
  {#if folders.length}
    <h3>{t('practice.pick.folders')}</h3>
    <div class="list">
      {#each folders as f}
        {@const ahead = !f.due || (f.days !== null && f.days >= 0)}
        <button type="button" class="row" data-place={f.folder.subject} disabled={!f.ready}
          onclick={() => onbegin({ kind: 'folder', folder_id: f.folder.id }, ahead)}>
          <Icon name="folder-closed" />
          <span>{f.folder.name}<small>{f.fact}</small></span>
          <small class="time">{!f.ready ? '' : ahead ? t('practice.pick.prepare') : tn('practice.pick.count', f.due)}</small>
          {#if f.ready}<Icon name="chevron-right" />{/if}
        </button>
      {/each}
    </div>
  {/if}
{/if}

<style>
  .title, .all, .number, .row, .bar, .legend, .legend small { display: flex; align-items: center; gap: 12px; }
  .title, .number { justify-content: space-between; }
  .title { flex-wrap: wrap; margin-bottom: 16px; }
  h2 { color: var(--text-strong); font-size: 24px; font-weight: var(--weight-medium); letter-spacing: var(--tracking-heading); }
  h3, small { display: block; font-size: var(--text-meta); color: var(--text-muted); font-weight: var(--weight-regular); }
  h3 { margin: 22px 0 8px; }
  button, .list, .chart {
    background-color: var(--surface);
    border: 0;
    border-radius: var(--radius-lg);
    color: var(--text-strong);
    box-shadow: inset 0 0 0 var(--border) var(--line);
  }
  button { cursor: pointer; text-align: left; width: 100%; transition: background-color var(--dur-fast) var(--ease-out); }
  button:disabled { cursor: default; }
  .all { gap: 24px; padding: 20px 24px; background-color: var(--surface-raised); }
  strong { font-weight: var(--weight-medium); }
  .all strong { font-size: 20px; }
  .start { background: var(--primary); color: var(--on-primary); padding: 9px 18px; border-radius: var(--radius-md); }
  .bar { flex: 1; gap: 3px; }
  i { display: block; height: 9px; background: var(--subject, var(--accent)); border-radius: 4px; }
  .subjects { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; }
  .subject {
    display: flex;
    flex-direction: column;
    padding: 16px;
    overflow-wrap: anywhere;
    min-height: 180px;
    background-image: linear-gradient(155deg, var(--subject-soft), transparent 68%);
  }
  .number { width: 100%; color: var(--subject); font-size: 30px; margin-bottom: 12px; }
  .subject :global(.icon), .row :global(.icon:first-child) {
    padding: 9px;
    border-radius: var(--radius-md);
    width: 36px;
    height: 36px;
    color: var(--subject);
    background-color: var(--subject-soft);
  }
  .time { color: var(--subject); }
  .subject .time { margin-top: auto; padding-top: 16px; }
  .names { display: -webkit-box; line-clamp: 3; -webkit-line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
  .row { font-size: var(--text-small); padding: 12px 16px; box-shadow: none; background: transparent; }
  .row + .row { border-top: var(--border) solid var(--line); border-radius: 0; }
  .row span { min-width: 0; flex: 1; overflow-wrap: anywhere; }
  .row > small { max-width: 39%; }
  .row :global(.icon) { flex: none; }
  .chart { display: grid; grid-template-columns: repeat(14, minmax(0,1fr)); padding: 24px 12px 12px; }
  .day { text-align: center; font-size: var(--text-small); }
  .stack { height: 100px; display: flex; flex-direction: column-reverse; width: 52%; margin: 0 auto 10px; }
  .stack i { border-bottom: 2px solid var(--surface); }
  .legend { flex-wrap: wrap; margin-top: 10px; }
  .legend small { gap: 6px; }
  .legend i { width: 10px; }
  @media (hover: hover) { button:enabled:hover { background-color: var(--hover); } }
  @media (max-width: 760px) {
    .subjects { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .subject { padding: 13px; }
    .all { flex-wrap: wrap; gap: 12px; justify-content: space-between; padding: 18px; }
    .bar { order: 1; flex-basis: 100%; }
    .row { gap: 7px; padding: 10px; }
    .row :global(.icon:last-child) { display: none; }
    .chart { grid-template-columns: repeat(7, minmax(0, 1fr)); row-gap: 12px; }
    .day small { font-size: var(--text-tiny); }
    .stack { height: 68px; }
    h2 { font-size: 21px; }
  }
  /* Two tiles on a narrow phone: the longest subject name stays in one piece. */
  @media (max-width: 400px) {
    .subject { padding-inline: 10px; }
    .subject strong { font-size: var(--text-small); }
  }
</style>

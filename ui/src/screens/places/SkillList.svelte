<script lang="ts">
  // The skills of a place: how firmly each sits and when it comes back. All computed by the core.
  import type { SkillRow } from '../../lib/bridge/places'
  import { data } from '../../lib/data/app.svelte'
  import { buildTaskQuote } from '../../lib/data/task-quote'
  import { knownTitle } from '../../lib/data/topic-title'
  import { dueText } from '../../lib/format'
  import { t } from '../../lib/i18n'
  import { lessonOfThread } from '../../lib/lessons/registry'
  import { router } from '../../lib/router/router.svelte'
  import { Button, Segmented } from '../../lib/ui'
  import { openTalkAbout } from './open-talk'
  import { nextSkillsFilter, type SkillsFilter } from './place-view'

  let { skills, placeKey = '', filter = $bindable<SkillsFilter>('all') }: { skills: SkillRow[]; placeKey?: string; filter?: SkillsFilter } = $props()

  const hasShaky = $derived(skills.some((s) => s.shaky === true))
  let lastPlace: string | null = null

  // Reset the filter when the place changes or nothing is shaky any more.
  $effect(() => {
    const changed = lastPlace !== null && lastPlace !== placeKey
    lastPlace = placeKey
    filter = nextSkillsFilter(filter, hasShaky, changed)
  })

  const shakyOnly = $derived(filter === 'shaky' && hasShaky)
  const shown = $derived(shakyOnly ? skills.filter((s) => s.shaky === true) : skills)
  const options = $derived([
    { value: 'all' as const, label: t('shell.skills.all') },
    { value: 'shaky' as const, label: t('shell.skills.shaky') },
  ])

  function discuss(skill: SkillRow, thread: string) {
    const title = knownTitle(skill.title)
    openTalkAbout(thread, buildTaskQuote({ prompt: title, label: title }))
  }
</script>

{#snippet face(skill: SkillRow)}
  <span class="bars" aria-hidden="true">
    {#each [1, 2, 3, 4] as n (n)}<i class:on={n <= skill.firm}></i>{/each}
  </span>
  <span class="name">
    <b>{knownTitle(skill.title)}</b>
    <small>{t(`shell.place.firm${skill.firm}`)}</small>
  </span>
  <small class:hot={skill.due}>{skill.due ? t('shell.place.dueToday') : dueText(new Date(skill.due_utc), new Date(data.now))}</small>
{/snippet}

{#if hasShaky}
  <div class="filter" data-testid="skills-filter">
    <Segmented size="sm" label={t('shell.place.skills')} {options} bind:value={filter} />
  </div>
{/if}

<ul class="skills">
  {#each shown as skill (`${skill.pack_id}/${skill.task_id}`)}
    {@const thread = skill.thread_id}
    <!-- A lesson opens as its page, which has no conversation to quote in. -->
    {@const canDiscuss = shakyOnly && skill.shaky === true && !!thread && !lessonOfThread(thread)}
    <li data-testid="place-skill" class:with-action={canDiscuss}>
      {#if thread}
        <button type="button" class="row" onclick={() => router.openThread(thread)}>{@render face(skill)}</button>
      {:else}
        <div class="row">{@render face(skill)}</div>
      {/if}
      {#if canDiscuss && thread}
        <Button variant="quiet" size="sm" class="discuss" data-testid="skill-discuss" onclick={() => discuss(skill, thread)}>
          {t('shell.skills.discuss')}
        </Button>
      {/if}
    </li>
  {/each}
</ul>

<style>
  .filter { display: flex; align-items: center; }
  .skills { display: flex; flex-direction: column; gap: var(--space-2); }
  li { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-1); border-radius: var(--radius-md); background: var(--surface-raised); }
  .row { display: flex; flex: 1 1 14rem; align-items: center; gap: var(--space-3); min-width: 0; min-height: var(--hit); padding: var(--space-2) var(--space-3); border: 0; border-radius: var(--radius-md); background: transparent; color: var(--text); text-align: left; }
  button.row { cursor: pointer; }
  li :global(.discuss) { flex: none; margin: 0 var(--space-2) 0 0; }
  .bars { display: flex; flex: none; align-items: flex-end; gap: 2px; height: 14px; }
  .bars i { width: 3px; height: 40%; border-radius: 1px; background: var(--line-strong); }
  .bars i:nth-child(2) { height: 60%; }
  .bars i:nth-child(3) { height: 80%; }
  .bars i:nth-child(4) { height: 100%; }
  .bars i.on { background: var(--subject); }
  .name { display: grid; flex: 1; min-width: 0; }
  .name b { font-weight: var(--weight-medium); overflow-wrap: anywhere; }
  small { color: var(--text-muted); font-size: var(--text-meta); }
  .hot { color: var(--warning); }
  @media (max-width: 480px) {
    li :global(.discuss) { margin: 0 var(--space-2) var(--space-2) var(--space-8); }
  }
</style>

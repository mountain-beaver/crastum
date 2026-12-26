<script lang="ts">
  // Skills: five groups from the skill registry. Rows follow D-54 (tag Preference / Active /
  // Required, a switch for preferences); details open in a sheet (D-53).
  import { content } from '../../lib/bridge/content'
  import { SKILL_GROUPS, skillKind, type Skill } from '../../lib/demo'
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Page, Row, Switch, Tabs, type IconName } from '../../lib/ui'
  import GroupTabs from './GroupTabs.svelte'
  import { skillPrefs } from './prefs.svelte'
  import SkillSheet from './SkillSheet.svelte'

  const icons: Record<Skill['group'], IconName> = {
    '0': 'route',
    '1': 'messages-square',
    '2': 'shapes',
    '3': 'clipboard-check',
    '4': 'book-open',
  }
  /** One icon per skill, so a list of rows scans by shape; an unknown skill gets its group’s icon. */
  const skillIcons: Record<string, IconName> = {
    diagnose: 'target',
    curriculum: 'route',
    lesson: 'notebook-pen',
    adapt: 'sliders-horizontal',
    question: 'circle-help',
    misconception: 'scan-eye',
    hint: 'lightbulb',
    teachback: 'messages-square',
    visual: 'wand-sparkles',
    plot: 'chart-spline',
    solid: 'box',
    motion: 'activity',
    simulation: 'orbit',
    exercise: 'square-stack',
    exam: 'clipboard-check',
    review: 'history',
    transfer: 'workflow',
    sources: 'library',
    audit: 'list-checks',
    language: 'book-marked',
  }
  const tabs = $derived(SKILL_GROUPS.map((g) => ({ id: g, label: t(`skills.group.${g}`), icon: icons[g] })))
  const group = $derived((router.tab ?? '0') as Skill['group'])
  const list = $derived(content.skills(group))

  // Below 560 px the groups are icon tabs (see GroupTabs) and rows drop their tile and chevron:
  // the tag and the switch need the width, and the tab icon already names the group.
  let narrow = $state(false)
  $effect(() => {
    const mq = matchMedia('(max-width: 559px)')
    const sync = () => (narrow = mq.matches)
    sync()
    mq.addEventListener('change', sync)
    return () => mq.removeEventListener('change', sync)
  })

  let open = $state(false)
  let current = $state<Skill>(content.skills()[0])

  function show(skill: Skill) {
    current = skill
    open = true
  }

  const tagTone = { preference: 'neutral', active: 'current', required: 'warning' } as const
  const select = (id: string) => router.setTab(id)
</script>

{#snippet rows()}
  <div data-testid="skill-list">
    {#each list as skill (skill.id)}
      {@const kind = skillKind(skill)}
      <div data-testid="skill-row" data-skill={skill.id} data-kind={kind}>
      <Row
        icon={narrow ? undefined : (skillIcons[skill.id] ?? icons[skill.group])}
        tone={kind === 'active' ? 'accent' : kind === 'required' ? 'warning' : 'neutral'}
        title={skill.name}
        fact={skill.purpose}
        tag={{ label: t(`skills.kind.${kind}`), tone: tagTone[kind] }}
        onclick={() => show(skill)}
        chevron={!narrow}
      >
        {#snippet right()}
          {#if kind === 'preference'}
            <Switch
              checked={skillPrefs.enabled(skill.id)}
              label={t('skills.use', { name: skill.name })}
              hideLabel
              testid="skill-switch"
              skill={skill.id}
              onchange={(on) => skillPrefs.set(skill.id, on)}
            />
          {/if}
        {/snippet}
      </Row>
      </div>
    {/each}
  </div>
  <p class="note">{t('skills.note')}</p>
{/snippet}

<Page title={t('skills.title')} subtitle={t('skills.subtitle')}>
  {#if narrow}
    <GroupTabs
      {tabs}
      selected={group}
      label={t('skills.tabs')}
      idPrefix="skills"
      onselect={select}
      heading={t('skills.groupCount', { group: t(`skills.group.${group}`), count: list.length })}
    >
      {@render rows()}
    </GroupTabs>
  {:else}
    <Tabs {tabs} selected={group} label={t('skills.tabs')} idPrefix="skills" onselect={select}>
      {@render rows()}
    </Tabs>
  {/if}
</Page>

<SkillSheet bind:open skill={current} />

<style>
  .note {
    margin-top: var(--space-4);
    padding: 0 var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }
</style>

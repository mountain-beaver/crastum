<script lang="ts">
  import { packIdOf } from '../../lib/data/ids'
  import { places } from '../../lib/data/places.svelte'
  import { locale, t } from '../../lib/i18n'
  import { Icon, IconButton } from '../../lib/ui'
  import { modShortcut } from '../../lib/ui/platform'
  import { PLACE_ICON } from '../../shell/place-icons'
  import { mapStore } from '../plan/map.svelte'
  import type { LessonPage } from './lesson-page.svelte'
  import PillMenu from './PillMenu.svelte'

  let { page }: { page: LessonPage } = $props()
  const topic = $derived(page.topic)
  const talk = $derived(page.talk)
  const group = $derived(places.groups.find(g => g.topics.some(th => th.id === page.current?.id)
    || g.folders.some(f => f.topics.some(th => th.id === page.current?.id))))
  const subjects = { math: 'mathematics', physics: 'physics', cs: 'computing', mine: 'other' } as const
  const subject = $derived(topic ? subjects[topic.subject] : group?.subject ?? 'other')
  const compact = $derived(page.narrow.current)
  const canMap = $derived(!!topic || !!page.generated)
  const hasMessages = $derived(!!page.thread?.messages.length)
  const items = $derived([
    ...(compact && canMap ? [{ id: 'open-map', label: t('plan.map.openMap') }] : []),
    ...(compact && (talk.canCheck || talk.checking) ? [{ id: 'check-understanding', label: t('lesson.check.start') }] : []),
    ...(hasMessages ? [{ id: 'find', label: t('lesson.find.open'), shortcut: modShortcut('F') }] : []),
    ...(hasMessages ? [{ id: 'latest', label: t('lesson.chat.latest') }] : []),
    ...(topic ? [{ id: 'task', label: t('lesson.error.finish') }] : []),
  ])

  function select(id: string) {
    if (id === 'open-map') mapStore.open(topic ? packIdOf(topic.id) : (page.generated?.pack_id ?? ''))
    if (id === 'check-understanding') talk.checkUnderstanding()
    if (id === 'find') page.find.openPanel()
    if (id === 'task') page.toTask()
    if (id === 'latest') void page.follow()
  }
</script>

<span class="mark" data-place={subject} aria-hidden="true"><Icon name={PLACE_ICON[subject]} /></span>
{#if topic && locale.current !== 'en'}
  <nav class="translated" aria-label={t('shell.breadcrumb')}>
    {#if !compact && topic.subject !== 'mine'}<span>{t(`shell.subject.${topic.subject}`)} /</span>{/if}
    <strong aria-current="page">{page.title}</strong>
  </nav>
{/if}
{#if !compact && (talk.canCheck || talk.checking)}
  <IconButton icon="clipboard-check" label={t('lesson.check.start')} data-testid="check-understanding" onclick={talk.checkUnderstanding} />
{/if}
<IconButton icon="notebook-pen" label={t('lesson.notes.open')} aria-expanded={page.notesOpen} data-testid="open-notes" onclick={() => (page.notesOpen = !page.notesOpen)} />
{#if !compact && topic}
  <IconButton icon="history" label={t('lesson.attempts.open')} data-testid="open-attempts" onclick={() => (page.attemptsOpen = true)} />
{/if}
{#if !compact && canMap}
  <IconButton icon="workflow" label={t('plan.map.openMap')} data-testid="open-map" onclick={() => select('open-map')} />
{/if}
{#if items.length && (compact || !topic)}
  <PillMenu icon="ellipsis" label={t('lesson.actions.menu')} kind="action" testid="lesson-menu" {items} onselect={select} below />
{/if}

<style>
  /* The shell supplies the breadcrumbs. The built-in catalogue has English titles only. */
  :global(.header .actions):has(.mark) { display: contents; }
  :global(.header .bar):has(.mark) :global(.toggle) { display: flex; order: -2; }
  :global(.header .bar):has(.translated) :global(.crumbs) { display: none; }
  .mark { color: var(--subject); display: flex; order: -1; }
  .mark :global(.icon) { width: var(--icon-sm); height: var(--icon-sm); }
  :global(.header .bar):has(.mark) :global(.title) {
    overflow-wrap: anywhere;
  }

  .translated {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: 1;
    min-width: 0;
    color: var(--text-muted);
    font-size: var(--text-nav);
    line-height: 1.2;
  }
  strong {
    color: var(--text);
    font-weight: var(--weight-medium);
    overflow-wrap: anywhere;
  }
</style>

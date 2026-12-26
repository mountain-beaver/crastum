<script lang="ts">
  // A subject page or a folder page: the ask field, the folders, the topics and the skills.
  import { daysLeft, places } from '../../lib/data/places.svelte'
  import { data } from '../../lib/data/app.svelte'
  import { t, tn } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Button, Icon, IconButton, PageHeading } from '../../lib/ui'
  import Menu from '../../lib/ui/Menu.svelte'
  import FolderDialog from '../../shell/FolderDialog.svelte'
  import { PLACE_ICON } from '../../shell/place-icons'
  import AskHere from './AskHere.svelte'
  import ExamCard from './ExamCard.svelte'
  import FolderCards from './FolderCards.svelte'
  import { openReview } from './open-review'
  import { placeOf, withdrawnForPlace } from './place-view'
  import PlaceTopics from './PlaceTopics.svelte'
  import SkillList from './SkillList.svelte'
  import WithdrawnList from './WithdrawnList.svelte'

  const place = $derived(placeOf(router.area, router.tab, places.groups, places.folders, places.skills))
  const placeKey = $derived(place ? (place.folder ? `folder:${place.folder.id}` : `subject:${place.subject}`) : '')
  const withdrawn = $derived(place ? withdrawnForPlace(places.withdrawn, place, data.threads, places.skills, (id) => data.viewOf(id).pack?.id) : [])
  const folder = $derived(place?.folder ?? null)

  $effect(() => {
    if (places.port && placeKey) void places.refreshWithdrawn()
  })
  const days = $derived(daysLeft(folder?.test_date ?? null, data.now))
  const scope = $derived(folder ? ({ kind: 'folder', folder_id: folder.id } as const) : ({ kind: 'subject', subject: place?.subject ?? 'other' } as const))
  const summary = $derived.by(() => {
    if (!place) return ''
    const topics = tn('shell.place.topicCount', place.topicCount)
    if (!place.skills.length) return topics
    return `${topics} · ${tn('shell.place.skillCount', place.skills.length)}, ${t('shell.place.held', { count: place.held })}`
  })

  let menu: HTMLButtonElement | null = $state.raw(null)
  /** The folder dialog: a new folder here, or the open one changed. */
  let dialog = $state<'new' | 'edit' | null>(null)

  function closeMenu(returnFocus: boolean) {
    if (returnFocus) menu?.focus()
    menu = null
  }
  function remove() {
    const target = folder
    closeMenu(false)
    if (!target) return
    places.removeFolder(target)
    router.go('subject', target.subject)
  }
  const actions = [
    { id: 'folder-edit', label: t('shell.place.edit'), run: () => { closeMenu(true); dialog = 'edit' } },
    { id: 'folder-delete', label: t('shell.place.delete'), danger: true, run: remove },
  ]
</script>

{#if place}
  <div class="page" data-flip data-place={place.subject} data-testid="place-page">
    {#if folder}
      <button type="button" class="crumb" onclick={() => router.go('subject', place.subject)}>
        <Icon name="arrow-left" />{t(`shell.place.${place.subject}`)}
      </button>
    {/if}
    <header>
      <span class="tile" aria-hidden="true"><Icon name={folder ? 'folder-closed' : PLACE_ICON[place.subject]} /></span>
      <div class="titles">
        <PageHeading text={folder?.name ?? t(`shell.place.${place.subject}`)} class="page-title" />
        <p>{summary}</p>
      </div>
      {#if places.computed && place.due > 0}
        <Button variant="primary" data-testid="place-review" onclick={() => openReview(scope)}>{t('shell.place.review', { count: place.due })}</Button>
      {/if}
      {#if folder}
        <IconButton icon="ellipsis" label={t('shell.place.actions', { title: folder.name })} aria-haspopup="menu" aria-expanded={!!menu}
          data-testid="folder-actions" onclick={(e) => (menu = menu ? null : e.currentTarget)} />
      {/if}
    </header>

    {#if folder?.test_date && days !== null && days >= 0}
      <ExamCard date={folder.test_date} {days} skills={place.skills}
        onprepare={places.computed && place.skills.some((s) => s.ready) ? () => openReview(scope, true) : undefined} />
    {/if}

    <AskHere subject={place.subject} folder={folder?.id ?? null} label={t(folder ? 'shell.place.askFolder' : 'shell.place.askSubject')} />

    {#if !folder && places.port}
      <section>
        <div class="group">
          <h2>{t('shell.place.folders')}</h2>
          <Button variant="ghost" size="sm" icon="folder-plus" data-testid="place-new-folder" onclick={() => (dialog = 'new')}>{t('shell.place.new')}</Button>
        </div>
        <FolderCards folders={place.folders} />
      </section>
    {/if}

    {#if place.topics.length}
      <section>
        <h2>{t(folder || !place.folders.length ? 'shell.place.topics' : 'shell.place.loose')}</h2>
        <PlaceTopics topics={place.topics} />
      </section>
    {:else if folder}
      <p class="muted" data-testid="place-empty">{t('shell.place.emptyFolder')}</p>
    {:else if !place.folders.length}
      <p class="muted" data-testid="place-empty">{t('shell.place.empty')}</p>
    {/if}

    {#if place.skills.length}
      <section>
        <h2>{t('shell.place.skills')}</h2>
        <SkillList skills={place.skills} {placeKey} />
      </section>
    {/if}

    {#if withdrawn.length}
      <WithdrawnList tasks={withdrawn} />
    {/if}
  </div>
{:else if places.status === 'failed'}
  <div class="page">
    <PageHeading text={t('shell.route.folder')} class="page-title" />
    <Button icon="rotate-ccw" data-testid="place-retry" onclick={() => void places.refresh()}>{t('action.retry')}</Button>
  </div>
{:else if places.status === 'ready' && data.status === 'ready'}
  <div class="page">
    <PageHeading text={t('shell.place.missing')} class="page-title" />
    <Button onclick={() => router.newSession()}>{t('shell.newSession')}</Button>
  </div>
{/if}

{#if menu}
  <Menu anchor={menu} label={t('shell.place.actions', { title: folder?.name ?? '' })} items={actions} onclose={closeMenu} />
{/if}
{#if dialog}
  <FolderDialog open folder={dialog === 'edit' ? folder : null} subject={place?.subject} onclose={() => (dialog = null)} />
{/if}

<style>
  .page { display: flex; flex-direction: column; gap: var(--space-5); width: min(var(--page-max), 100% - 2 * var(--page-gutter)); margin: 0 auto; padding: clamp(20px, 3vh, 36px) 0 64px; }
  header { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-4); }
  .tile { display: grid; flex: none; place-items: center; width: 52px; height: 52px; border-radius: var(--radius-lg); background: var(--subject-soft); color: var(--subject); }
  .titles { flex: 1 1 8rem; min-width: 0; overflow-wrap: anywhere; }
  .titles :global(.page-title) { line-height: var(--leading-tight); text-wrap: balance; }
  .titles p, .muted { color: var(--text-muted); font-size: var(--text-meta); }
  /* The header's breadcrumb has the subject, except on a narrow screen, where it is hidden. */
  .crumb { display: none; align-self: flex-start; align-items: center; gap: 6px; min-height: var(--hit); border: 0; background: transparent; color: var(--text-muted); font-size: var(--text-meta); cursor: pointer; }
  section { display: flex; flex-direction: column; gap: var(--space-3); }
  .group { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--space-2); }
  h2 { color: var(--text-muted); font-size: var(--text-meta); font-weight: var(--weight-medium); }
  /* On a phone the title keeps the width: Review takes a row of its own under it. */
  @media (max-width: 649px) {
    .crumb { display: flex; }
  }
  @media (max-width: 480px) {
    header :global([data-testid='place-review']) { order: 1; flex-basis: 100%; }
    /* A long word of a name stays whole beside the icon and the menu. */
    .titles :global(.page-title) { font-size: 1.375rem; }
  }
</style>

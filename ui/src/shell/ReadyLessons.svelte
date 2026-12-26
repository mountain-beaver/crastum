<script lang="ts">
  // The sidebar's "Built-in lessons": by subject, the built-in topics and the ready lessons of the
  // registry (D-122). The section and each subject fold, and the choice is remembered. One that was
  // opened has a thread: it can be put into a folder or a subject, by its menu or by dragging.
  import { content } from '../lib/bridge/content'
  import type { ThreadSummary } from '../lib/bridge/wire'
  import { data, threadIdOf } from '../lib/data/app.svelte'
  import { topicTitle } from '../lib/data/topic-title'
  import type { Topic, TopicId } from '../lib/demo'
  import { demoStorage } from '../lib/demo/storage'
  import { inLanguage, t } from '../lib/i18n'
  import { CATALOGUE, extraSubjects, lessonsIn } from '../lib/lessons/listing'
  import { lessonOf, type LessonId } from '../lib/lessons/registry'
  import { router } from '../lib/router/router.svelte'
  import { isSolved, SUBJECT_ICON, threadOf } from '../screens/start/model'
  import { Icon, IconButton } from '../lib/ui'
  import { PLACE_ICON } from './place-icons'
  import { readFolds, toggleFold } from './topic-folds'

  interface Props {
    /** Called after a topic was opened: the drawer closes. */
    onnavigate: () => void
    /** Thread of the row whose menu is open. */
    menu: string | null
    /** Opens or closes the menu of a row; absent where nothing can be placed. */
    onmenu?: (th: ThreadSummary, anchor: HTMLButtonElement) => void
    onmenukey: (e: KeyboardEvent, th: ThreadSummary, anchor: HTMLButtonElement) => void
  }

  let { onnavigate, menu, onmenu, onmenukey }: Props = $props()

  const BUILTIN = 'builtin'
  const FOLD_KEY = 'folded'
  const uid = $props.id()

  /** A lesson of a subject without built-in topics brings its own group. */
  const subjects = $derived([
    ...content.subjects().map((s) => ({
      id: s.id as string,
      name: s.name,
      icon: SUBJECT_ICON[s.id],
      topics: content.topics().filter((tp) => tp.subject === s.id),
      lessons: s.id === 'mine' ? [] : lessonsIn(CATALOGUE[s.id]),
    })),
    ...extraSubjects().map((s) => ({ id: s as string, name: t(`shell.place.${s}`), icon: PLACE_ICON[s], topics: [] as Topic[], lessons: lessonsIn(s) })),
  ])

  /** Group of the open built-in topic or ready lesson, when one is open. */
  function openSubject(): string | null {
    if (router.area === 'course') return subjects.find((s) => (s.lessons as string[]).includes(router.tab ?? ''))?.id ?? null
    if (router.area !== 'lesson') return null
    const th = content.thread(router.threadId)
    if (!th || th.topic === null) return null
    return content.topic(th.topic)?.subject ?? null
  }

  function initialFolds(): string[] {
    const known = [BUILTIN, ...subjects.map((s) => s.id)]
    const stored = readFolds(demoStorage.getJson(FOLD_KEY) ?? [BUILTIN], known)
    const open = openSubject()
    return open ? stored.filter((id) => id !== BUILTIN && id !== open) : stored
  }

  let folds = $state<string[]>(initialFolds())
  const builtinFolded = $derived(folds.includes(BUILTIN))

  function fold(id: string) {
    folds = toggleFold(folds, id)
    demoStorage.setJson(FOLD_KEY, folds)
  }

  function openTopic(tp: Topic) {
    const th = threadOf(tp.id)
    if (!th) return
    router.openThread(th.id)
    onnavigate()
  }

  function openLesson(id: LessonId) {
    router.go('course', id)
    onnavigate()
  }
</script>

{#snippet row(id: TopicId | LessonId, title: string, active: boolean, testid: string, open: () => void)}
  {@const th = data.threadSummary(threadIdOf(id))}
  {@const solved = isSolved(id)}
  <button type="button" class="open" class:on={active} aria-current={active ? 'page' : undefined} data-testid={testid}
    draggable={!!onmenu && !!th} ondragstart={(e) => { if (th) e.dataTransfer?.setData('application/x-crastum-topic', th.id) }} onclick={open}>
    <span class="title">{title}</span>
    {#if solved}
      <span class="solved"><Icon name="check" /><span class="sr-only">{t('shell.topic.solved')}</span></span>
    {/if}
  </button>
  {#if onmenu && th}
    <IconButton class="action" icon="ellipsis" size="sm" label={t('shell.topic.actions', { title })} aria-haspopup="menu"
      aria-expanded={menu === th.id} data-testid="builtin-menu"
      onclick={(e) => onmenu(th, e.currentTarget)} onkeydown={(e) => onmenukey(e, th, e.currentTarget)} />
  {/if}
{/snippet}

<section class="section">
  <h2 class="heading">
    <button
      type="button"
      class="fold"
      aria-expanded={!builtinFolded}
      aria-controls="{uid}-builtin"
      data-testid="builtin-fold"
      onclick={() => fold(BUILTIN)}
    >
      <span class="fold-label">{t('shell.builtinTopics')}</span>
      <Icon name={builtinFolded ? 'chevron-right' : 'chevron-down'} class="chev" />
    </button>
  </h2>
  <div class="fold-body" class:unfolded={!builtinFolded} id="{uid}-builtin" inert={builtinFolded} aria-hidden={builtinFolded}>
    <div class="fold-inner">
      {#each subjects as subject (subject.id)}
        {@const subjectFolded = folds.includes(subject.id)}
        <div class="subject" data-subject={subject.id}>
          <h3 class="subject-head">
            <button
              type="button"
              class="subject-fold"
              aria-expanded={!subjectFolded}
              aria-controls="{uid}-{subject.id}"
              data-testid="subject-fold"
              data-subject={subject.id}
              onclick={() => fold(subject.id)}
            >
              <Icon name={subject.icon} />
              <span class="subject-name">{subject.name}</span>
              <Icon name={subjectFolded ? 'chevron-right' : 'chevron-down'} class="chev" />
            </button>
          </h3>
          <div class="fold-body" class:unfolded={!subjectFolded} id="{uid}-{subject.id}" inert={subjectFolded} aria-hidden={subjectFolded}>
            <div class="fold-inner">
              <ul class="list" aria-label={subject.name}>
                {#each subject.topics as tp (tp.id)}
                  {@const th = threadOf(tp.id)}
                  {@const active = router.area === 'lesson' && !!th && router.threadId === th.id}
                  <li class="row" class:on={active} class:menu-open={menu === threadIdOf(tp.id)} data-testid="builtin-topic" data-topic={tp.id}>
                    {@render row(tp.id, topicTitle(tp.id), active, 'builtin-open', () => openTopic(tp))}
                  </li>
                {/each}
                {#each subject.lessons as id (id)}
                  {@const active = router.area === 'course' && router.tab === id}
                  <li class="row" class:on={active} class:menu-open={menu === threadIdOf(id)} data-testid="builtin-lesson" data-lesson={id}>
                    {@render row(id, inLanguage(lessonOf(id).title), active, 'lesson-open', () => openLesson(id))}
                  </li>
                {/each}
              </ul>
            </div>
          </div>
        </div>
      {/each}
    </div>
  </div>
</section>

<style>
  .section {
    min-width: 0;
  }

  .heading {
    margin: 0;
    padding: var(--space-4) 0 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
    letter-spacing: 0;
  }

  .fold,
  .subject-fold {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    width: 100%;
    min-height: 28px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }

  .fold-label,
  .subject-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .subject-name {
    flex: 1;
  }

  .fold :global(.chev),
  .subject-fold :global(.chev) {
    width: 12px;
    height: 12px;
    color: var(--text-muted);
  }

  .fold-body {
    display: grid;
    grid-template-rows: 0fr;
    opacity: 0;
    transition:
      grid-template-rows var(--dur-panel) var(--ease-spring),
      opacity var(--fade-panel) var(--ease-spring);
  }

  /* Not `open`: that is the class of a row, and its padding would move everything inside. */
  .fold-body.unfolded {
    grid-template-rows: 1fr;
    opacity: 1;
  }

  .fold-inner {
    min-height: 0;
    overflow: hidden;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .subject + .subject {
    margin-top: 2px;
  }

  .subject-head {
    margin: 0;
    font-size: inherit;
    font-weight: inherit;
  }

  .subject-fold {
    min-height: 30px;
    color: var(--fg-nav);
    font-size: var(--text-nav);
    letter-spacing: var(--tracking-nav);
  }

  .subject-fold :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
    color: var(--text-muted);
  }

  .row {
    display: flex;
    align-items: center;
    min-height: 34px;
    border-radius: var(--radius-md);
    color: var(--fg-nav);
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }

  .row.on {
    background: var(--selected);
    color: var(--text);
    box-shadow: var(--selection-shadow);
  }

  .open {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: 1;
    min-width: 0;
    min-height: 34px;
    padding: 0 10px 0 calc(10px + var(--icon-sm) + 8px);
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: inherit;
    font-size: var(--text-nav);
    letter-spacing: var(--tracking-nav);
    text-align: left;
    cursor: pointer;
  }

  /* A long name takes a second line: Russian titles do not fit the sidebar in one. */
  .title {
    flex: 1;
    min-width: 0;
    padding-block: var(--space-1);
    overflow-wrap: anywhere;
    line-height: 1.3;
  }

  /* Always in its place, seen on hover, on focus and where nothing hovers: as on the rows above. */
  .row :global(.action) {
    margin-right: 4px;
    opacity: 0;
    transition: opacity var(--dur-fast) var(--ease-out);
  }

  .row:focus-within :global(.action),
  .row.menu-open :global(.action) {
    opacity: 1;
  }

  .solved {
    display: inline-flex;
    flex: none;
    align-items: center;
    color: var(--success);
  }

  .solved :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  @media (hover: none) {
    .row :global(.action) {
      opacity: 1;
    }
  }

  @media (hover: hover) {
    .row:hover :global(.action) {
      opacity: 1;
    }

    .row:not(.on):hover {
      background: var(--hover);
      color: var(--text);
    }

    .fold:hover,
    .subject-fold:hover {
      background: var(--hover);
      color: var(--text);
    }

    .subject-fold:hover :global(.icon) {
      color: var(--text);
    }
  }

  @media (pointer: coarse), (max-width: 649px) {
    .fold,
    .subject-fold,
    .row,
    .open {
      min-height: var(--hit);
    }

    .row :global(.action) {
      opacity: 1;
    }
  }
</style>

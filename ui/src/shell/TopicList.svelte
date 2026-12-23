<script lang="ts">
  // My topics with their action menu (Rename, Pin or Unpin, Delete with confirmation) and the
  // collapsible Built-in topics grouped by subject, with a quiet check on solved ones. Folds are
  // remembered; the group with the open topic is shown on load. Rows match the sidebar items.
  import { tick } from 'svelte'
  import { content } from '../lib/bridge/content'
  import { renameTopic, pinTopic, deleteTopic } from '../lib/data/topics'
  import type { LearnerThread, SubjectId, Topic } from '../lib/demo'
  import { demoStorage } from '../lib/demo/storage'
  import { relativeTime } from '../lib/format'
  import { t } from '../lib/i18n'
  import { router } from '../lib/router/router.svelte'
  import { isSolved, SUBJECT_ICON, threadOf } from '../screens/start/model'
  import { Button, Dialog, Icon, IconButton, toast } from '../lib/ui'
  import { readFolds, toggleFold } from './topic-folds'
  import TopicMenu from './TopicMenu.svelte'

  interface Props {
    /** Called after a topic was opened: the drawer closes. */
    onnavigate: () => void
  }

  let { onnavigate }: Props = $props()

  const BUILTIN = 'builtin'
  const FOLD_KEY = 'folded'
  const uid = $props.id()
  let root: HTMLDivElement | undefined = $state()
  let myHeading: HTMLHeadingElement | undefined = $state()

  const own = $derived(content.learnerThreads())
  const subjects = $derived(content.subjects())

  /** Subject of the open built-in topic, when the lesson screen has one open. */
  function openBuiltinSubject(): SubjectId | null {
    if (router.area !== 'lesson') return null
    const th = content.thread(router.threadId)
    if (!th || th.topic === null) return null
    return content.topic(th.topic)?.subject ?? null
  }

  function initialFolds(): string[] {
    const known = [BUILTIN, ...content.subjects().map((s) => s.id)]
    const stored = readFolds(demoStorage.getJson(FOLD_KEY), known)
    const open = openBuiltinSubject()
    return open ? stored.filter((id) => id !== BUILTIN && id !== open) : stored
  }

  let folds = $state<string[]>(initialFolds())
  const builtinFolded = $derived(folds.includes(BUILTIN))

  function fold(id: string) {
    folds = toggleFold(folds, id)
    demoStorage.setJson(FOLD_KEY, folds)
  }

  function whenOf(th: LearnerThread): string {
    return th.updatedUtc === null ? '' : relativeTime(new Date(th.updatedUtc), content.now())
  }

  function openOwnTopic(th: LearnerThread) {
    router.openThread(th.id)
    onnavigate()
  }

  function openBuiltinTopic(tp: Topic) {
    const th = threadOf(tp.id)
    if (!th) return
    router.openThread(th.id)
    onnavigate()
  }

  // ---------------------------------------------------------------- action menu

  let menu: { thread: LearnerThread; anchor: HTMLButtonElement; focus: 'first' | 'last' } | null = $state.raw(null)

  function openMenu(th: LearnerThread, anchor: HTMLButtonElement, edge: 'first' | 'last' = 'first') {
    menu = { thread: th, anchor, focus: edge }
  }

  function closeMenu(returnFocus: boolean) {
    const anchor = menu?.anchor
    menu = null
    if (returnFocus) anchor?.focus({ preventScroll: true })
  }

  function toggleMenu(th: LearnerThread, anchor: HTMLButtonElement) {
    if (menu?.thread.id === th.id) closeMenu(true)
    else openMenu(th, anchor)
  }

  function onMenuKey(e: KeyboardEvent, th: LearnerThread, anchor: HTMLButtonElement) {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
    e.preventDefault()
    openMenu(th, anchor, e.key === 'ArrowUp' ? 'last' : 'first')
  }

  function chooseRename() {
    const th = menu?.thread
    closeMenu(true)
    if (th) askRename(th)
  }

  function choosePin() {
    const th = menu?.thread
    closeMenu(true)
    if (th) void pinTopic(th.id, !th.pinned)
  }

  function chooseDelete() {
    const th = menu?.thread
    closeMenu(true)
    if (th) askDelete(th)
  }

  function rowButton(id: string): HTMLButtonElement | null {
    if (!root) return null
    for (const row of root.querySelectorAll<HTMLElement>('[data-testid="topic-row"]')) {
      if (row.dataset.topicId === id) return row.querySelector<HTMLButtonElement>('[data-testid="topic-open"]')
    }
    return null
  }

  // ---------------------------------------------------------------- rename

  let renameOpen = $state(false)
  let renameTarget: LearnerThread | null = $state.raw(null)
  let renameValue = $state('')
  let renameBusy = $state(false)
  let renameInput: HTMLInputElement | undefined = $state()

  function askRename(th: LearnerThread) {
    renameTarget = th
    renameValue = th.title
    renameBusy = false
    renameOpen = true
  }

  $effect(() => {
    if (!renameOpen) return
    void renameInput
    void tick().then(() => {
      if (!renameOpen || !renameInput) return
      renameInput.focus({ preventScroll: true })
      renameInput.select()
    })
  })

  async function saveRename() {
    const target = renameTarget
    if (!target || !renameValue.trim() || renameBusy) return
    renameBusy = true
    const ok = await renameTopic(target.id, renameValue)
    renameBusy = false
    if (ok && renameTarget?.id === target.id) renameOpen = false
  }

  function onRenameClosed() {
    renameTarget = null
    renameBusy = false
  }

  // ---------------------------------------------------------------- delete

  let deleteOpen = $state(false)
  let deleteTarget: LearnerThread | null = $state.raw(null)
  let deleteConfirmed = $state(false)
  let deleteBusy = $state(false)

  function askDelete(th: LearnerThread) {
    deleteTarget = th
    deleteConfirmed = false
    deleteOpen = true
  }

  function confirmDelete() {
    if (deleteConfirmed || deleteBusy) return
    deleteConfirmed = true
    deleteOpen = false
  }

  function onDeleteClosed() {
    const th = deleteTarget
    const confirmed = deleteConfirmed
    deleteTarget = null
    deleteConfirmed = false
    if (confirmed && th) void runDelete(th)
  }

  async function runDelete(th: LearnerThread) {
    if (deleteBusy) return
    deleteBusy = true
    const list = content.learnerThreads()
    const index = list.findIndex((x) => x.id === th.id)
    const nextId = index >= 0 ? (list[index + 1]?.id ?? null) : null
    const ok = await deleteTopic(th.id)
    deleteBusy = false
    if (!ok) return
    toast.show(t('shell.topic.deleted'))
    await tick()
    const next = nextId ? rowButton(nextId) : null
    if (next) next.focus({ preventScroll: true })
    else myHeading?.focus({ preventScroll: true })
  }
</script>

<div class="topic-list" bind:this={root}>
  <section class="section" aria-labelledby="{uid}-mine">
    <h2 class="heading" id="{uid}-mine" tabindex="-1" bind:this={myHeading}>{t('shell.myTopics')}</h2>
    {#if own.length === 0}
      <p class="empty" data-testid="topics-empty">{t('shell.topics.empty')}</p>
    {:else}
      <ul class="list" aria-label={t('shell.myTopics')}>
        {#each own as th (th.id)}
          {@const active = router.area === 'lesson' && router.threadId === th.id}
          {@const rel = whenOf(th)}
          <li
            class="row"
            class:on={active}
            class:menu-open={menu?.thread.id === th.id}
            data-testid="topic-row"
            data-topic-id={th.id}
          >
            <button
              type="button"
              class="open"
              class:on={active}
              aria-current={active ? 'page' : undefined}
              data-testid="topic-open"
              onclick={() => openOwnTopic(th)}
            >
              {#if th.pinned}
                <span class="pinned"><Icon name="bookmark" /><span class="sr-only">{t('shell.topic.pinned')}</span></span>
              {/if}
              <span class="title">{th.title}</span>
            </button>
            <span class="tail">
              {#if rel}<span class="when">{rel}</span>{/if}
              <IconButton
                class="action"
                icon="ellipsis"
                size="sm"
                label={t('shell.topic.actions', { title: th.title })}
                aria-haspopup="menu"
                aria-expanded={menu?.thread.id === th.id}
                data-testid="topic-menu"
                onclick={(e) => toggleMenu(th, e.currentTarget)}
                onkeydown={(e) => onMenuKey(e, th, e.currentTarget)}
              />
            </span>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <section class="section">
    <h2 class="heading builtin-heading">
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
    <div
      class="fold-body builtin"
      class:open={!builtinFolded}
      id="{uid}-builtin"
      inert={builtinFolded}
      aria-hidden={builtinFolded}
    >
      <div class="fold-inner">
        {#each subjects as subject (subject.id)}
          {@const subjectFolded = folds.includes(subject.id)}
          {@const topics = content.topics().filter((tp) => tp.subject === subject.id)}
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
                <Icon name={SUBJECT_ICON[subject.id]} />
                <span class="subject-name">{subject.name}</span>
                <Icon name={subjectFolded ? 'chevron-right' : 'chevron-down'} class="chev" />
              </button>
            </h3>
            <div
              class="fold-body"
              class:open={!subjectFolded}
              id="{uid}-{subject.id}"
              inert={subjectFolded}
              aria-hidden={subjectFolded}
            >
              <div class="fold-inner">
                <ul class="list builtin-list" aria-label={subject.name}>
                  {#each topics as tp (tp.id)}
                    {@const th = threadOf(tp.id)}
                    {@const active = router.area === 'lesson' && !!th && router.threadId === th.id}
                    <li class="row builtin-row" class:on={active} data-testid="builtin-topic" data-topic={tp.id}>
                      <button
                        type="button"
                        class="open"
                        class:on={active}
                        aria-current={active ? 'page' : undefined}
                        data-testid="builtin-open"
                        onclick={() => openBuiltinTopic(tp)}
                      >
                        <span class="title">{tp.title}</span>
                        {#if isSolved(tp.id)}
                          <span class="solved"><Icon name="check" /><span class="sr-only">{t('shell.topic.solved')}</span></span>
                        {/if}
                      </button>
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
</div>

{#if menu}
  <TopicMenu
    anchor={menu.anchor}
    title={menu.thread.title}
    pinned={menu.thread.pinned}
    focus={menu.focus}
    onrename={chooseRename}
    onpin={choosePin}
    ondelete={chooseDelete}
    onclose={closeMenu}
  />
{/if}

<Dialog
  bind:open={renameOpen}
  title={t('shell.topic.renameTitle')}
  onclose={onRenameClosed}
>
  <div class="field">
    <label class="name" for="{uid}-rename">{t('shell.topic.renameLabel')}</label>
    <input
      id="{uid}-rename"
      class="text"
      type="text"
      maxlength="120"
      autocomplete="off"
      spellcheck="false"
      data-initial-focus
      data-testid="topic-rename-input"
      bind:this={renameInput}
      bind:value={renameValue}
      onkeydown={(e) => {
        if (e.key === 'Enter' && !e.isComposing) {
          e.preventDefault()
          void saveRename()
        }
      }}
    />
  </div>
  {#snippet footer()}
    <Button data-testid="topic-rename-cancel" onclick={() => (renameOpen = false)}>{t('action.cancel')}</Button>
    <Button
      variant="primary"
      disabled={!renameValue.trim() || renameBusy}
      data-testid="topic-rename-save"
      onclick={() => void saveRename()}>{t('shell.topic.save')}</Button
    >
  {/snippet}
</Dialog>

<Dialog
  bind:open={deleteOpen}
  title={t('shell.topic.deleteTitle', { title: deleteTarget?.title ?? '' })}
  description={t('shell.topic.deleteBody')}
  onclose={onDeleteClosed}
>
  {#snippet footer()}
    <Button data-initial-focus data-testid="topic-delete-cancel" onclick={() => (deleteOpen = false)}>{t('action.cancel')}</Button>
    <Button variant="primary" data-testid="topic-delete-confirm" onclick={confirmDelete}>{t('shell.topic.delete')}</Button>
  {/snippet}
</Dialog>

<style>
  .topic-list {
    font-size: var(--text-nav);
    letter-spacing: var(--tracking-nav);
  }

  .section {
    min-width: 0;
  }

  .heading {
    margin: 0;
    padding: var(--space-2) 10px var(--space-1);
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
    letter-spacing: 0;
  }

  .heading:focus-visible {
    outline-offset: -2px;
  }

  .builtin-heading {
    padding: var(--space-4) 0 0;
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
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .fold :global(.chev),
  .subject-fold :global(.chev) {
    width: 12px;
    height: 12px;
    color: var(--text-muted);
  }

  .empty {
    padding: 2px 10px var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: 1.4;
    letter-spacing: 0;
  }

  .fold-body {
    display: grid;
    grid-template-rows: 0fr;
    opacity: 0;
    transition:
      grid-template-rows var(--dur-panel) var(--ease-spring),
      opacity var(--fade-panel) var(--ease-spring);
  }

  .fold-body.open {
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
    gap: 2px;
    min-height: 34px;
    padding-right: 4px;
    border-radius: var(--radius-md);
    color: var(--fg-nav);
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }

  .row.on {
    background: var(--selected);
    color: var(--text);
  }

  .open {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: 1;
    min-width: 0;
    min-height: 34px;
    padding: 0 4px 0 10px;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: inherit;
    font-size: var(--text-nav);
    letter-spacing: var(--tracking-nav);
    text-align: left;
    cursor: pointer;
  }

  .builtin-row {
    padding-right: 0;
  }

  .builtin-row .open {
    padding-left: calc(10px + var(--icon-sm) + 8px);
    padding-right: 10px;
  }

  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .pinned {
    display: inline-flex;
    flex: none;
    align-items: center;
    color: var(--text-muted);
  }

  .pinned :global(.icon) {
    width: 12px;
    height: 12px;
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

  .tail {
    display: grid;
    flex: none;
    align-items: center;
    justify-items: end;
    min-width: var(--control-h-sm);
  }

  .when {
    grid-area: 1 / 1;
    /* At opacity 0 it still paints above the button: it must not take the press. */
    pointer-events: none;
    padding-right: 6px;
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-variant-numeric: tabular-nums;
    letter-spacing: 0;
    white-space: nowrap;
    opacity: 1;
    transition: opacity var(--dur-fast) var(--ease-out);
  }

  .tail :global(.action) {
    grid-area: 1 / 1;
    opacity: 0;
    transition: opacity var(--dur-fast) var(--ease-out);
  }

  .row:focus-within :global(.action),
  .row.menu-open :global(.action) {
    opacity: 1;
  }

  .row:focus-within .when,
  .row.menu-open .when {
    opacity: 0;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .name {
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .text {
    width: 100%;
    min-height: var(--control-h);
    padding: 0 var(--space-3);
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text-strong);
    font-size: var(--text-small);
  }

  .text:focus {
    border-color: var(--focus-ring);
  }

  @media (hover: none) {
    .tail :global(.action) {
      opacity: 1;
    }

    .when {
      opacity: 0;
    }
  }

  @media (hover: hover) {
    .row:hover :global(.action) {
      opacity: 1;
    }

    .row:hover .when {
      opacity: 0;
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

  @media (pointer: coarse) {
    .fold,
    .subject-fold {
      min-height: var(--hit);
    }

    .row,
    .open {
      min-height: var(--hit);
    }

    .text {
      font-size: 16px;
    }
  }
</style>

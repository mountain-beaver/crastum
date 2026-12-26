<script lang="ts">
  import { actAtOnce } from '../lib/ui/motion'
  import { tick, untrack } from 'svelte'
  import { data } from '../lib/data/app.svelte'
  import { daysLeft, openThreadId, placeOfThread, places, threadName } from '../lib/data/places.svelte'
  import type { Subject } from '../lib/bridge/places'
  import type { ThreadSummary } from '../lib/bridge/wire'
  import Field from '../lib/ui/Field.svelte'
  import FolderDialog from './FolderDialog.svelte'
  import Menu from '../lib/ui/Menu.svelte'
  import type { Folder } from '../lib/bridge/places'
  import PlaceRow from './PlaceRow.svelte'
  import { content } from '../lib/bridge/content'
  import { focusIsFree, undoOffer } from '../lib/data/deleting'
  import { exportTopic, renameTopic, pinTopic } from '../lib/data/topics'
  import { demoStorage } from '../lib/demo/storage'
  import { relativeTime } from '../lib/format'
  import { t } from '../lib/i18n'
  import { router } from '../lib/router/router.svelte'
  import { Button, Dialog, Icon, IconButton, toast } from '../lib/ui'
  import { clearNewAnswer, replyStateOf } from '../screens/lesson/replies'
  import ReadyLessons from './ReadyLessons.svelte'
  import { toggleFold } from './topic-folds'
  import TopicMenu from './TopicMenu.svelte'

  interface Props {
    /** Called after a topic was opened: the drawer closes. */
    onnavigate: () => void
  }

  let { onnavigate }: Props = $props()

  const uid = $props.id()
  let root: HTMLDivElement | undefined = $state()
  let myHeading: HTMLHeadingElement | undefined = $state()

  let creating = $state(false)
  function whenOf(th: ThreadSummary): string {
    return relativeTime(new Date(th.updated_utc), content.now())
  }

  function openOwnTopic(th: ThreadSummary) {
    clearNewAnswer(th.id)
    router.openThread(th.id)
    onnavigate()
  }

  // ---------------------------------------------------------------- action menu

  /** A placed lesson has a row here and one among the ready lessons: `ready` says whose menu is open. */
  let menu: { thread: ThreadSummary; anchor: HTMLButtonElement; focus: 'first' | 'last'; ready: boolean } | null = $state.raw(null)
  const menuOf = (id: string, ready: boolean) => menu?.thread.id === id && menu.ready === ready

  function openMenu(th: ThreadSummary, anchor: HTMLButtonElement, edge: 'first' | 'last' = 'first', ready = false) {
    menu = { thread: th, anchor, focus: edge, ready }
  }

  function closeMenu(returnFocus: boolean) {
    const anchor = menu?.anchor
    menu = null
    if (returnFocus) anchor?.focus({ preventScroll: true })
  }

  function toggleMenu(th: ThreadSummary, anchor: HTMLButtonElement, ready = false) {
    if (menuOf(th.id, ready)) closeMenu(true)
    else openMenu(th, anchor, 'first', ready)
  }

  function onMenuKey(e: KeyboardEvent, th: ThreadSummary, anchor: HTMLButtonElement, ready = false) {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
    e.preventDefault()
    openMenu(th, anchor, e.key === 'ArrowUp' ? 'last' : 'first', ready)
  }

  function chooseRename() {
    const th = menu?.thread
    closeMenu(true)
    if (th) askRename(th)
  }

  function choosePin() {
    const th = menu?.thread
    const anchor = menu?.anchor
    closeMenu(true)
    if (th) void follow(pinTopic(th.id, !th.pinned), () => (anchor?.isConnected ? anchor : rowButton(th.id)))
  }

  // A row changes place at the press, and back on a refusal: the focus goes with it.
  async function follow(done: Promise<unknown>, at: () => HTMLElement | null | undefined) {
    const keep = () => {
      if (document.activeElement === document.body) (at() ?? myHeading)?.focus({ preventScroll: true })
    }
    await tick()
    keep()
    await done
    await tick()
    keep()
  }

  function chooseExport() {
    const th = menu?.thread
    closeMenu(true)
    if (th) void exportTopic(th.id)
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
  let renameTarget: ThreadSummary | null = $state.raw(null)
  let renameValue = $state('')
  let renameInput: HTMLInputElement | undefined = $state()

  function askRename(th: ThreadSummary) {
    renameTarget = th
    renameValue = th.title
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
    const typed = renameValue
    if (!target || !typed.trim()) return
    const saved = renameTopic(target.id, typed)
    endRename()
    void follow(saved, () => rowButton(target.id))
    // Refused (shown): the typed name comes back in its field, unless another one is being typed.
    if (!(await saved) && !renameOpen) {
      askRename(target)
      renameValue = typed
    }
  }

  function endRename() {
    renameOpen = false
    const id = renameTarget?.id
    renameTarget = null
    if (id) void tick().then(() => rowButton(id)?.focus())
  }

  // ---------------------------------------------------------------- delete

  let deleteOpen = $state(false)
  let deleteTarget: ThreadSummary | null = $state.raw(null)
  let deleteConfirmed = $state(false)

  function askDelete(th: ThreadSummary) {
    deleteTarget = th
    deleteConfirmed = false
    deleteOpen = true
  }

  function confirmDelete() {
    if (deleteConfirmed) return
    deleteConfirmed = true
    actAtOnce()
    deleteOpen = false
  }

  function onDeleteClosed() {
    const th = deleteTarget
    const confirmed = deleteConfirmed
    deleteTarget = null
    deleteConfirmed = false
    if (confirmed && th) void runDelete(th)
  }

  const offer = undoOffer()

  // A second deletion does not wait for the first: each row leaves at its own press.
  async function runDelete(th: ThreadSummary) {
    const open = router.area === 'lesson' && router.threadId === th.id
    // The row takes its menu button with it: the focus goes to the heading now.
    const removed = places.remove(th.id)
    myHeading?.focus({ preventScroll: true })
    const finish = await removed
    if (!finish) return
    const toastId = toast.show(t('shell.topic.deleted'), {
      action: { label: t('shell.place.undo'), run: () => void finish(true) },
    })
    offer.hold(toastId, finish)
    // An open topic gave way to Start, which took the focus for its field.
    if (focusIsFree(document.activeElement, open)) myHeading?.focus({ preventScroll: true })
    onnavigate()
  }

  $effect(() => {
    const id = toast.status?.id
    untrack(() => offer.settle(id))
  })

  const treeKey = 'place-folds'
  const saved = demoStorage.getJson<unknown>(treeKey)
  let changed = $state<string[]>(Array.isArray(saved) ? saved.filter((v): v is string => typeof v === 'string') : [])
  let more = $state<string[]>([])

  function toggle(key: string) {
    changed = toggleFold(changed, key)
    demoStorage.setJson(treeKey, changed)
  }
  function reveal(subject: Subject, folder: string | null) {
    if (changed.includes(subject)) toggle(subject)
    if (folder && !changed.includes('folder/' + folder)) toggle('folder/' + folder)
  }
  // ---------------------------------------------------------------- folder actions

  let folderMenu: { folder: Folder; anchor: HTMLButtonElement } | null = $state.raw(null)
  let editing: Folder | null = $state.raw(null)

  function closeFolderMenu(returnFocus: boolean) {
    const anchor = folderMenu?.anchor
    folderMenu = null
    if (returnFocus) anchor?.focus({ preventScroll: true })
  }

  function folderActions(folder: Folder) {
    return [
      { id: 'folder-edit', label: t('shell.place.edit'), run: () => { closeFolderMenu(true); editing = folder } },
      { id: 'folder-delete', label: t('shell.place.delete'), danger: true, run: () => {
        closeFolderMenu(false)
        if (router.area === 'folder' && router.tab === folder.id) router.go('subject', folder.subject)
        places.removeFolder(folder)
        myHeading?.focus({ preventScroll: true })
      } },
    ]
  }

  async function move(id: string, subject: Subject, folder: string | null) {
    closeMenu(true)
    if (!data.threads.some((th) => th.id === id && !th.archived)) return
    // The row is in its new place at the press: the branch opens and the focus follows it.
    const moved = places.move(id, subject, folder)
    const branch = folder ? `folder/${folder}` : subject
    if (!more.includes(branch)) more = [...more, branch]
    reveal(subject, folder)
    await tick()
    rowButton(id)?.focus()
    await follow(moved, () => rowButton(id))
  }
  $effect(() => {
    const id = openThreadId()
    if (!id) return
    clearNewAnswer(id)
    const groups = places.groups
    untrack(() => {
      for (const group of groups) {
        const f = group.folders.find((f) => f.topics.some((th) => th.id === id))
        const index = (f ?? group).topics.findIndex((th) => th.id === id)
        if (index < 0) continue
        reveal(group.subject, f?.folder.id ?? null)
        const branch = f ? 'folder/' + f.folder.id : group.subject
        if (index >= 5 && !more.includes(branch)) more = [...more, branch]
      }
    })
  })
</script>

{#snippet rows(topics: ThreadSummary[], key: string)}
  <ul class="list" aria-label={t('shell.myTopics')}>
    {#each topics.slice(0, more.includes(key) ? topics.length : 5) as th (th.id)}
      {@const active = openThreadId() === th.id}
      {@const title = threadName(th)}
      <li class="row" class:on={active} class:menu-open={menuOf(th.id, false)} data-testid="topic-row" data-topic-id={th.id}>
        {#if renameOpen && renameTarget?.id === th.id}
          <div class="rename" role="dialog" aria-label={t('shell.topic.renameTitle')}>
            <Field label={t('shell.topic.renameLabel')} compact maxlength={120} autocomplete="off"
              data-testid="topic-rename-input" bind:element={renameInput} bind:value={renameValue}
              onkeydown={(e) => {
                if (e.isComposing) return
                // Focus moves back to the row while the key is still down: without this the same Enter
                // presses the row and opens the renamed topic.
                if (e.key === 'Enter') { e.preventDefault(); void saveRename() }
                else if (e.key === 'Escape') { e.preventDefault(); endRename() }
              }} />
            <IconButton icon="x" size="sm" label={t('action.cancel')} data-testid="topic-rename-cancel" onclick={endRename} />
            <IconButton icon="check" size="sm" label={t('shell.topic.save')} disabled={!renameValue.trim()}
              data-testid="topic-rename-save" onclick={saveRename} />
          </div>
        {:else}
          <button
            type="button"
            class="open"
            draggable={!!places.port}
            ondragstart={(e) => e.dataTransfer?.setData('application/x-crastum-topic', th.id)}
            class:on={active}
            aria-current={active ? 'page' : undefined}
            data-testid="topic-open"
            onclick={() => openOwnTopic(th)}
          >
            {#if th.pinned}
              <span class="pinned"><Icon name="bookmark" /><span class="sr-only">{t('shell.topic.pinned')}</span></span>
            {/if}
            <span class="title">{title}</span>
          </button>
          {@const status = replyStateOf(th.id)}
          <span class="tail" class:has-status={status !== null}>
            {#if status}
              <span class="status-dot" class:answering={status === 'answering'} data-testid="topic-status" data-status={status}>
                <span class="dot" aria-hidden="true"></span>
                <span class="sr-only">{t(status === 'answering' ? 'shell.topic.answering' : 'shell.topic.newAnswer')}</span>
              </span>
            {:else}
              <span class="when">{whenOf(th)}</span>
            {/if}
            <IconButton
              class="action"
              icon="ellipsis"
              size="sm"
              label={t('shell.topic.actions', { title })}
              aria-haspopup="menu"
              aria-expanded={menuOf(th.id, false)}
              data-testid="topic-menu"
              onclick={(e) => toggleMenu(th, e.currentTarget)}
              onkeydown={(e) => onMenuKey(e, th, e.currentTarget)}
            />
          </span>
        {/if}
      </li>
    {/each}
  </ul>
  {#if topics.length > 5 && !more.includes(key)}
    <button class="fold more" type="button" onclick={() => more = [...more, key]}>
      {t('shell.place.more', { count: topics.length - 5 })}
    </button>
  {/if}
{/snippet}

<div class="topic-list" bind:this={root}>
  <section class="section" aria-labelledby="{uid}-mine">
    <div class="head">
      <h2 class="heading" id="{uid}-mine" tabindex="-1" bind:this={myHeading}>{t('shell.myTopics')}</h2>
      {#if places.port}
        <IconButton icon="folder-plus" label={t('shell.place.new')} onclick={() => creating = true} />
      {/if}
    </div>
    {#each places.groups as group (group.subject)}
      {@const key = group.subject}
      <div data-place={key}>
        <PlaceRow subject={key} title={t(`shell.place.${key}`)} expanded={!changed.includes(key)} due={group.due}
          ontoggle={() => toggle(key)} {onnavigate} onmove={(id) => move(id, key, null)} />
        {#if !changed.includes(key)}
          <div class="children">
            {#each group.folders as item (item.folder.id)}
              {@const folder = item.folder}
              {@const branch = 'folder/' + folder.id}
              <PlaceRow subject={key} folder={folder.id} title={folder.name} expanded={changed.includes(branch)}
                days={daysLeft(folder.test_date, data.now)} ontoggle={() => toggle(branch)} {onnavigate}
                onmove={(id) => move(id, key, folder.id)} onmenu={(anchor) => (folderMenu = { folder, anchor })} />
              {#if changed.includes(branch)}
                <div class="children">
                  {#if !item.topics.length}<p class="empty">{t('shell.place.drop')}</p>{/if}
                  {@render rows(item.topics, branch)}
                </div>
              {/if}
            {/each}
            {@render rows(group.topics, key)}
          </div>
        {/if}
      </div>
    {:else}
      <p class="empty" data-testid="topics-empty">{t('shell.topics.empty')}</p>
    {/each}
  </section>

  <ReadyLessons {onnavigate} menu={menu?.ready ? menu.thread.id : null}
    onmenu={places.port ? (th, anchor) => toggleMenu(th, anchor, true) : undefined}
    onmenukey={(e, th, anchor) => onMenuKey(e, th, anchor, true)} />
</div>

{#if menu}
  <TopicMenu
    anchor={menu.anchor}
    title={threadName(menu.thread)}
    place={placeOfThread(data.threadSummary(menu.thread.id))}
    pinned={menu.thread.pinned}
    focus={menu.focus}
    onmove={(subject, folder) => { if (menu) void move(menu.thread.id, subject, folder) }}
    own={menu.thread.kind === 'own' ? { rename: chooseRename, pin: choosePin, remove: chooseDelete, exportFile: data.host === 'native' ? chooseExport : undefined } : undefined}
    onclose={closeMenu}
  />
{/if}

<FolderDialog bind:open={creating} oncreate={reveal} />
{#if editing}
  <FolderDialog open folder={editing} onclose={() => (editing = null)} />
{/if}
{#if folderMenu}
  <Menu anchor={folderMenu.anchor} label={t('shell.place.actions', { title: folderMenu.folder.name })} items={folderActions(folderMenu.folder)} onclose={closeFolderMenu} />
{/if}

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

  .fold {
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

  .empty {
    padding: 2px 10px var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: 1.4;
    letter-spacing: 0;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 1px;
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

  .status-dot {
    grid-area: 1 / 1;
    pointer-events: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding-right: 8px;
    opacity: 1;
    transition: opacity var(--dur-fast) var(--ease-out);
  }

  .dot {
    width: 7px;
    height: 7px;
    border-radius: var(--radius-pill);
    background: var(--accent);
  }

  .status-dot.answering .dot {
    animation: topic-pulse var(--dur-pulse) var(--ease-move) infinite;
  }

  @keyframes topic-pulse {
    50% {
      opacity: 0.3;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .status-dot.answering .dot {
      animation: none;
    }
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
  .row.menu-open .when,
  .row:focus-within .status-dot,
  .row.menu-open .status-dot {
    opacity: 0;
  }

  .rename {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: center;
    width: 100%;
  }
  .head { display: flex; align-items: center; justify-content: space-between; min-height: var(--hit); }
  .children { margin-left: 14px; padding-left: 2px; border-left: var(--border) solid var(--hairline); }
  .children > .list .open, .more { padding-left: 26px; }
  .children .children .open { padding-left: 12px; }
  .more { color: var(--text-muted); font-size: var(--text-meta); }
  .row.on { box-shadow: var(--selection-shadow); }
  .when { font-size: var(--text-tiny); }
  .children .open { font-size: 13px; color: var(--text); }
  @media (hover: none) {
    .tail.has-status {
      display: flex;
      align-items: center;
      gap: 2px;
    }

    .tail.has-status .status-dot {
      padding-right: 2px;
      opacity: 1;
    }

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

    .row:hover .when,
    .row:hover .status-dot {
      opacity: 0;
    }

    .row:not(.on):hover {
      background: var(--hover);
      color: var(--text);
    }

    .fold:hover {
      background: var(--hover);
      color: var(--text);
    }
  }

  @media (pointer: coarse), (max-width: 649px) {
    .fold {
      min-height: var(--hit);
    }

    .row,
    .open {
      min-height: var(--hit);
    }

    .when { display: none; }
    .tail.has-status { display: flex; align-items: center; gap: 2px; }
    .tail.has-status .status-dot { padding-right: 2px; opacity: 1; }
    .tail :global(.action) { opacity: 1; }
  }
</style>

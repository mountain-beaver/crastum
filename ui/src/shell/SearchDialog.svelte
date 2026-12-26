<script lang="ts">
  // Ctrl/Cmd K: topics, notes, built-in models, actions and settings in one list. Combobox over
  // a listbox: the focus stays in the field, Arrow keys, Home and End move the highlight
  // (aria-activedescendant), Enter runs the highlighted row (the first one by default).
  import { actAtOnce } from '../lib/ui/motion'
  import { SEARCH_WORDS } from '../lib/data/search-words'
  import { tick } from 'svelte'
  import type { MessageSearchHit } from '../lib/bridge/wire'
  import { content } from '../lib/bridge/content'
  import { data, threadIdOf } from '../lib/data/app.svelte'
  import { inLanguage, locale, t, tn } from '../lib/i18n'
  import { LESSON_IDS, lessonOf } from '../lib/lessons/registry'
  import Icon from '../lib/icons/Icon.svelte'
  import { router } from '../lib/router/router.svelte'
  import { AREA_TABS } from '../lib/router/routes'
  import { theme } from '../lib/theme/theme.svelte'
  import { Dialog, Kbd } from '../lib/ui'
  import { lessonRequest } from '../screens/lesson/state.svelte'
  import { find } from '../screens/settings/find.svelte'
  import { SETTINGS } from '../screens/settings/search-index'
  import { sectionOf } from '../screens/settings/sections'
  import { layout } from './layout.svelte'
  import { MessageSearchRunner, paletteGroups, type Entry, type Group, type GroupId } from './palette'
  import { themeAction, toggleTheme } from './theme-toggle'

  interface Props {
    open: boolean
    onnewsession: () => void
    onsidebar: () => void
    onshortcuts?: () => void
  }

  let { open = $bindable(), onnewsession, onsidebar, onshortcuts }: Props = $props()
  const uid = $props.id()
  let query = $state('')
  let active = $state(0)
  let messageHits: readonly MessageSearchHit[] = $state.raw([])
  let waiting = $state(false)
  let list: HTMLDivElement | undefined = $state()
  let pending: (() => void) | null = null

  const messageSearch = new MessageSearchRunner(
    (q) => (data.port ? data.port.messageSearch({ query: q }) : Promise.resolve([])),
    (hits, asked) => {
      messageHits = hits
      waiting = asked
    },
  )

  /** Conversations and ready lessons, the latest first. */
  function topics(): Entry[] {
    const talks = [...content.learnerThreads(), ...content.threads()].map((th): [number, Entry] => [th.updatedUtc ?? 0, {
      key: `topic-${th.id}`,
      group: 'topics',
      label: content.threadTitle(th),
      meta: content.threadSubject(th).name,
      words: th.topic ? SEARCH_WORDS[th.topic] : data.threadSummary(th.id)?.search_words,
      icon: 'messages-square',
      run: () => router.openThread(th.id),
    }])
    const lessons = LESSON_IDS.map((id): [number, Entry] => {
      const { title, about, subject } = lessonOf(id)
      return [data.threadSummary(threadIdOf(id))?.updated_utc ?? 0, {
        key: `course-${id}`,
        group: 'topics',
        label: inLanguage(title),
        meta: t(`shell.place.${subject}`),
        words: Object.values<string>(title),
        more: Object.values<string>(about).join(' '),
        icon: 'book-open',
        run: () => router.go('course', id),
      }]
    })
    return [...talks, ...lessons].sort((a, b) => b[0] - a[0]).map(([, entry]) => entry)
  }

  function notes(): Entry[] {
    return data.notes.flatMap((n): Entry[] => {
      const body = n.body.trim()
      const th = n.thread_id ? content.thread(n.thread_id) : content.threads().find((x) => x.topic === n.topic)
      if (!body || !th) return []
      return [{ key: `note-${n.id}`, group: 'notes', label: content.threadTitle(th), meta: body.split('\n')[0], more: body, icon: 'notebook-pen', run: () => router.openThread(th.id) }]
    })
  }

  const models = (): Entry[] =>
    AREA_TABS.lab.map((id) => ({ key: `model-${id}`, group: 'models', label: t(`lab.tab.${id}`), icon: 'box', run: () => router.go('lab', id) }))

  function actions(): Entry[] {
    const sidebar = layout.compact ? ('shell.sidebar.openMenu' as const) : layout.expanded ? ('shell.sidebar.hide' as const) : ('shell.sidebar.show' as const)
    const rows: [string, string, Entry['icon'], () => void, string[]?][] = [
      ['new', t('shell.newSession'), 'square-pen', onnewsession, ['alt', 'N']],
      ['review', t('shell.route.practice'), 'list-checks', () => router.go('practice', 'review')],
      ['plan', t('shell.route.plan'), 'route', () => router.go('plan')],
      ['theme', themeAction(), theme.scheme === 'dark' ? 'sun' : 'moon', toggleTheme],
      ['sidebar', t(sidebar), 'panel-left', onsidebar, ['mod', 'B']],
      ...(onshortcuts ? [['shortcuts', t('settings.shortcuts'), 'keyboard', onshortcuts, ['?']] as [string, string, Entry['icon'], () => void, string[]?]] : []),
      ['settings', t('shell.settings'), 'settings-2', () => router.go('settings'), ['mod', ',']],
    ]
    return rows.map(([key, label, icon, run, keys]) => ({ key: `action-${key}`, group: 'actions', label, icon, run, keys }))
  }

  function settings(): Entry[] {
    const web = data.host === 'web'
    const touch = matchMedia('(pointer: coarse)').matches
    return SETTINGS.filter((s) => !(s.desktop && web) && !(s.keyboard && touch)).map((s) => ({
      key: `setting-${s.id}`,
      group: 'settings',
      label: t(s.title),
      meta: t(sectionOf(s.section).title),
      more: t(s.words),
      icon: sectionOf(s.section).icon,
      run: () => find.open(s),
    }))
  }

  function messages(): Entry[] {
    return messageHits.flatMap((hit): Entry[] => {
      const th = content.thread(hit.thread_id)
      if (!th) return []
      return [{
        key: `message-${hit.thread_id}-${hit.message_id}`,
        group: 'messages',
        label: `${content.threadTitle(th)}: ${hit.snippet}`,
        icon: 'messages-square',
        run: () => {
          lessonRequest.message = { threadId: hit.thread_id, messageId: hit.message_id }
          router.openThread(hit.thread_id)
          // Forget the request if that topic did not open as a lesson conversation.
          if (router.area !== 'lesson' || router.threadId !== hit.thread_id) lessonRequest.message = null
        },
      }]
    })
  }

  // Nothing is collected while the dialog is closed; the last list stays while it fades out.
  let last: Group[] = []
  const groups = $derived.by(() => {
    if (open) last = paletteGroups(query, [...topics(), ...notes(), ...models(), ...actions(), ...settings(), ...messages()], locale.tag)
    return last
  })
  const flat = $derived(groups.flatMap((g) => g.entries))
  const optionId = (i: number) => `${uid}-opt-${i}`

  const heading = (id: GroupId) => t(id === 'topics' && !query.trim() ? 'shell.search.group.recent' : `shell.search.group.${id}`)

  // Every opening starts with an empty field and the first result highlighted.
  $effect(() => {
    if (open) {
      query = ''
      active = 0
    }
  })

  // A new query starts at the first result.
  $effect(() => {
    void query
    active = 0
  })

  // Debounced host search across conversation messages; cancels and clears on close or query change.
  $effect(() => {
    messageSearch.update(open, query)
    return () => messageSearch.stop()
  })

  // Keep the highlight inside the list when async rows disappear, without jumping when they arrive.
  $effect(() => {
    if (flat.length === 0) active = 0
    else if (active >= flat.length) active = flat.length - 1
  })

  function choose(entry: Entry) {
    pending = entry.run
    actAtOnce()
    open = false
  }

  async function moveTo(i: number) {
    if (!flat.length) return
    active = (i + flat.length) % flat.length
    await tick()
    const row = list?.querySelector('[aria-selected="true"]')
    // The first row of a group keeps its heading in view.
    if (row && !row.previousElementSibling?.matches('[role="option"]')) row.parentElement?.scrollIntoView({ block: 'nearest' })
    row?.scrollIntoView({ block: 'nearest' })
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.isComposing) return
    const to: Record<string, number> = { ArrowDown: active + 1, ArrowUp: active - 1, Home: 0, End: flat.length - 1 }
    if (e.key in to && !e.shiftKey) {
      e.preventDefault()
      void moveTo(to[e.key])
    } else if (e.key === 'Enter') {
      e.preventDefault()
      const entry = flat[active]
      if (entry) choose(entry)
    }
  }

  // Run after the dialog has closed, so the page heading can take focus.
  function afterClose() {
    const run = pending
    pending = null
    run?.()
  }
</script>

<Dialog closable bind:open title={t('shell.search.title')} onclose={afterClose}>
  <div class="palette" data-palette>
    <label class="field">
      <Icon name="search" />
      <span class="sr-only">{t('shell.search.label')}</span>
      <input
        type="search"
        role="combobox"
        autocomplete="off"
        spellcheck="false"
        aria-expanded={flat.length > 0}
        aria-controls={flat.length ? `${uid}-list` : undefined}
        aria-autocomplete="list"
        aria-activedescendant={flat.length ? optionId(active) : undefined}
        bind:value={query}
        placeholder={t('shell.search.placeholder')}
        data-initial-focus
        {onkeydown}
      />
    </label>
    <p class="sr-only" role="status">{query.trim() && flat.length ? tn('shell.search.found', flat.length) : ''}</p>
    {#if flat.length}
      <div class="results" id="{uid}-list" role="listbox" tabindex="-1" aria-label={t('shell.search.results')} bind:this={list}>
        {#each groups as g (g.id)}
          <div role="group" aria-labelledby="{uid}-g-{g.id}">
            <div class="heading" id="{uid}-g-{g.id}" role="presentation">{heading(g.id)}</div>
            {#each g.entries as entry (entry.key)}
              {@const i = flat.indexOf(entry)}
              <!-- Keyboard access is the field above (activedescendant); the option itself is not focusable. -->
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_interactive_supports_focus -->
              <div
                class="option"
                id={optionId(i)}
                role="option"
                aria-selected={i === active}
                data-testid="search-result"
                data-key={entry.key}
                onclick={() => choose(entry)}
                onpointermove={() => (active = i)}
              >
                <Icon name={entry.icon} />
                <span class="label">{entry.label}</span>
                {#if entry.meta}<span class="meta">{entry.meta}</span>{/if}
                {#if entry.keys}<span class="keys" aria-hidden="true"><Kbd keys={entry.keys} /></span>{/if}
              </div>
            {/each}
          </div>
        {/each}
      </div>
    {:else if !waiting}
      <p class="none">{t('shell.search.empty')}</p>
    {/if}
    <p class="hints" aria-hidden="true">
      <span><Kbd keys={['↑']} /><Kbd keys={['↓']} />{t('shell.search.move')}</span>
      <span><Kbd keys={['enter']} />{t('shell.search.choose')}</span>
      <span><Kbd keys={['escape']} />{t('shell.search.close')}</span>
    </p>
  </div>
</Dialog>

<style>
  /* A palette: wider than a confirmation and hung from the top, so it does not jump as the list
     grows and shrinks. The doubled class outranks the dialog's own placement. */
  :global(dialog.layer.dialog:has([data-palette]) > .panel.panel) {
    top: min(12vh, 112px);
    width: min(560px, 100vw - 32px);
    max-height: calc(100dvh - min(12vh, 112px) - 16px);
    transform: translate(-50%, 0) scale(0.98);
  }

  :global(dialog.layer.dialog[data-state='open']:has([data-palette]) > .panel.panel) {
    transform: translate(-50%, 0);
  }

  @media (prefers-reduced-motion: reduce) {
    :global(dialog.layer.dialog:has([data-palette]) > .panel.panel),
    :global(dialog.layer.dialog[data-state]:has([data-palette]) > .panel.panel) {
      transform: translate(-50%, 0);
    }
  }

  /* With a mouse and keys on a wide window the field speaks for itself. Touch and narrow windows
     keep the title and close; so does a keyboard that reaches the close button. */
  @media (pointer: fine) and (min-width: 650px) {
    :global(dialog.layer.dialog:has([data-palette]) .head:not(:focus-within)) {
      position: absolute;
      width: 1px;
      min-height: 0;
      height: 1px;
      padding: 0;
      overflow: hidden;
      clip-path: inset(50%);
    }
  }

  :global(dialog.layer.dialog:has([data-palette]) .body) {
    display: flex;
    flex-direction: column;
    padding: var(--space-2);
    overflow: hidden;
  }

  .palette {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .field {
    display: flex;
    flex: none;
    align-items: center;
    gap: 8px;
    min-height: 40px;
    padding: 0 12px;
    border: var(--border) solid var(--field-border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text-muted);
  }

  .field:focus-within {
    border-color: var(--focus-ring);
  }

  input {
    flex: 1;
    width: 0;
    min-width: 0;
    min-height: 38px;
    border: 0;
    background: transparent;
    color: var(--text);
    font-size: var(--text-small);
  }

  input:focus-visible {
    outline: none;
  }

  input::placeholder {
    color: var(--text-muted);
  }

  .results {
    flex: 0 1 auto;
    max-height: min(400px, 56dvh);
    min-height: 0;
    margin-top: var(--space-2);
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
  }

  .heading {
    padding: var(--space-2) 10px var(--space-1);
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .option {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 36px;
    padding: var(--space-1) 10px;
    border-radius: var(--radius-sm);
    color: var(--text);
    cursor: pointer;
    transition: background-color var(--dur-fast) var(--ease-out);
  }

  .option[aria-selected='true'] {
    background: var(--accent-soft);
    color: var(--text-strong);
  }

  .option :global(.icon) {
    flex: none;
    color: var(--text-muted);
  }

  .option[aria-selected='true'] :global(.icon) {
    color: var(--accent-text);
  }

  .label {
    flex: 1 1 auto;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .meta {
    flex: 0 1 auto;
    max-width: 45%;
    min-width: 0;
    overflow: hidden;
    color: var(--text-muted);
    font-size: var(--text-meta);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .keys {
    flex: none;
  }

  .none {
    margin-top: var(--space-3);
    padding: 0 10px var(--space-2);
    color: var(--text-muted);
  }

  .hints {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    gap: var(--space-4);
    margin-top: var(--space-2);
    padding: var(--space-2) 10px 0;
    border-top: var(--border) solid var(--line);
    color: var(--text-muted);
    font-size: var(--text-tiny);
  }

  .hints span {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
  }

  @media (pointer: coarse) {
    .option {
      min-height: var(--hit);
    }

    input {
      font-size: 16px;
    }

    .hints {
      display: none;
    }
  }

  /* Landscape phones: the list takes what is left. */
  @media (max-height: 480px) {
    .results {
      max-height: none;
    }

    .hints {
      display: none;
    }
  }
</style>

<script lang="ts">
  // Find in topic (V7, approved variant C): replaces the header with a search field over the
  // conversation column and hangs the list of questions or match snippets underneath.
  import { tick, untrack } from 'svelte'
  import { t } from '../../lib/i18n'
  import { Icon, IconButton } from '../../lib/ui'
  import { ownFrame } from '../../lib/ui/window-frame'
  import type { LessonPage } from './lesson-page.svelte'

  let { page }: { page: LessonPage } = $props()

  const find = $derived(page.find)
  let listEl: HTMLDivElement | undefined = $state()
  /** A frequent pair of letters has thousands of matches: the list shows those around the current one. */
  const MAX_ROWS = 100
  let from = $state(0)
  $effect.pre(() => {
    const last = Math.max(0, find.hits.length - MAX_ROWS)
    const around = find.cur - MAX_ROWS / 2
    // While the keyboard is in the list its rows stay.
    const kept = untrack(() => (listEl?.contains(document.activeElement) ? from : around))
    from = Math.max(0, Math.min(kept, last))
  })
  const rows = $derived(find.hits.slice(from, from + MAX_ROWS))

  const showList = $derived(
    !find.folded && (find.typed || find.questions.length > 0),
  )

  // Keep the active row visible inside the dropdown list as matches or questions update.
  $effect(() => {
    if (!showList || !listEl) return
    void find.cur
    void find.currentQuestion
    void find.typed
    const box = listEl
    void tick().then(() => {
      box.querySelector<HTMLElement>('.row.at')?.scrollIntoView({ block: 'nearest' })
    })
  })

  const firstRow = () => listEl?.querySelector<HTMLElement>('.row.at') ?? listEl?.querySelector<HTMLElement>('.row')

  /** Shows further matches beyond the end of the list and goes on to the next one. */
  function further(row: HTMLElement, step: 1 | -1): boolean {
    const to = Number(row.dataset.index) + step
    if (!(to >= 0 && to < find.hits.length)) return false
    from = Math.max(0, Math.min(from + (step * MAX_ROWS) / 2, find.hits.length - MAX_ROWS))
    void tick().then(() => listEl?.querySelector<HTMLElement>(`[data-index="${to}"]`)?.focus())
    return true
  }

  function onInputKey(e: KeyboardEvent) {
    if (e.isComposing) return
    if (e.key === 'Enter') {
      e.preventDefault()
      find.enterFromInput(e.shiftKey)
    } else if (e.key === 'ArrowDown') {
      if (!find.typed && !find.questions.length) return
      if (find.typed && !find.hits.length) return
      e.preventDefault()
      if (find.folded) {
        find.unfold()
        void tick().then(() => firstRow()?.focus())
      } else {
        firstRow()?.focus()
      }
    }
  }

  function onListKey(e: KeyboardEvent) {
    const row = (e.target as HTMLElement | null)?.closest<HTMLElement>('.row')
    if (!row) return
    if (e.key === 'ArrowDown') {
      e.preventDefault()
      const next = row.nextElementSibling
      if (next instanceof HTMLElement && next.matches('.row')) next.focus()
      else further(row, 1)
    } else if (e.key === 'ArrowUp') {
      e.preventDefault()
      const prev = row.previousElementSibling
      if (prev instanceof HTMLElement && prev.matches('.row')) prev.focus()
      else if (!further(row, -1)) find.input?.focus({ preventScroll: true })
    }
  }

  function keepFieldFocus(e: MouseEvent) {
    e.preventDefault()
  }
</script>

<section
  class="find"
  class:own={ownFrame}
  role="search"
  aria-label={t('lesson.find.open')}
  data-testid="find-panel"
  data-folded={find.folded ? 'true' : 'false'}
>
  <div class="top">
    <label class="fld">
      <span class="ico" aria-hidden="true"><Icon name="search" /></span>
      <input
        bind:this={find.input}
        type="text"
        value={find.query}
        placeholder={t('lesson.find.placeholder')}
        aria-label={t('lesson.find.placeholder')}
        autocomplete="off"
        spellcheck="false"
        data-testid="find-input"
        oninput={(e) => find.setQuery(e.currentTarget.value)}
        onclick={() => find.unfold()}
        onkeydown={onInputKey}
      />
      <span class="n" role="status" data-testid="find-count">{find.counter}</span>
    </label>

    {#if find.hits.length > 0}
      <span class="walk">
        <IconButton
          icon="chevron-up"
          label={t('lesson.find.prev')}
          tip={false}
          data-testid="find-prev"
          onmousedown={keepFieldFocus}
          onclick={() => find.step(-1)}
        />
        <IconButton
          icon="chevron-down"
          label={t('lesson.find.next')}
          tip={false}
          data-testid="find-next"
          onmousedown={keepFieldFocus}
          onclick={() => find.step(1)}
        />
      </span>
    {/if}

    <IconButton
      icon="x"
      label={t('action.close')}
      tip={false}
      data-testid="find-close"
      onclick={() => find.close(false)}
    />
  </div>

  {#if showList}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="list" bind:this={listEl} data-testid="find-list" onkeydown={onListKey}>
      {#if !find.typed}
        <div class="cap">{t('lesson.find.questions')}</div>
        {#each find.questions as q, i (q.id)}
          <button
            type="button"
            class="row"
            class:at={i === find.currentQuestion}
            aria-current={i === find.currentQuestion ? 'true' : undefined}
            data-testid="find-question"
            data-message-id={q.id}
            onclick={() => find.chooseQuestion(q.id)}
          >
            <span class="k">{q.number}</span>
            <span class="t">{q.text}</span>
          </button>
        {/each}
      {:else if !find.hits.length}
        <div class="none" data-testid="find-none">{t('shell.search.empty')}</div>
      {:else}
        {#each rows as h, n (`${h.messageId}:${h.blockIndex}:${h.rawStart}`)}
          {@const i = from + n}
          <button
            type="button"
            class="row"
            class:at={i === find.cur}
            aria-current={i === find.cur ? 'true' : undefined}
            data-testid="find-hit"
            data-index={i}
            onclick={() => find.chooseHit(i)}
          >
            <span class="k">{h.questionNumber > 0 ? h.questionNumber : ''}</span>
            <span class="t">{h.snippet.before}<mark>{h.snippet.match}</mark>{h.snippet.after}</span>
          </button>
        {/each}
      {/if}
    </div>
  {/if}
</section>

<style>
  :global(::highlight(find)) {
    background-color: var(--mark);
    color: var(--text-strong);
  }

  :global(::highlight(now)) {
    background-color: var(--mark-now);
    color: var(--mark-ink);
  }

  :global([data-message-id][data-find-current='true']) {
    border-radius: var(--radius-md);
    outline: 2px solid var(--control-border-strong);
    outline-offset: 4px;
  }

  .find {
    position: absolute;
    top: 0;
    right: 0;
    left: 0;
    z-index: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    height: var(--header-h);
    pointer-events: none;
  }

  .top {
    display: flex;
    align-items: center;
    gap: 2px;
    width: min(var(--content-max), 100% - 2 * var(--page-gutter));
    min-width: 0;
    pointer-events: auto;
  }

  .fld {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    height: max(36px, var(--hit));
    padding: 0 var(--space-1) 0 11px;
    border: var(--border) solid var(--field-border);
    border-radius: 9px;
    background: var(--bg);
    color: var(--text-muted);
  }

  .fld:focus-within {
    border-color: var(--focus-ring);
  }

  .ico {
    display: flex;
    flex: none;
  }

  .ico :global(.icon) {
    width: var(--icon);
    height: var(--icon);
  }

  .fld input {
    flex: 1;
    width: 0;
    min-width: 0;
    height: calc(max(36px, var(--hit)) - 2px);
    border: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--text-small);
    outline: 0;
  }

  .fld input::placeholder {
    color: var(--text-muted);
  }

  .n {
    flex: none;
    padding-right: 7px;
    font-size: var(--text-meta);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .walk {
    display: flex;
    flex: none;
  }

  .list {
    position: absolute;
    top: calc(var(--header-h) - 2px);
    width: min(var(--content-max), 100% - 2 * var(--page-gutter));
    max-height: min(430px, 62vh);
    padding: var(--space-1) 6px 6px;
    overflow-x: hidden;
    overflow-y: auto;
    overscroll-behavior: contain;
    border: var(--border) solid var(--line);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-2);
    scrollbar-width: thin;
    scrollbar-color: var(--scrollbar) transparent;
    pointer-events: auto;
  }

  /* The window's own buttons stay at the right end of the header. */
  .own {
    --window-buttons: 134px;
  }

  .own .top {
    --edge: max(var(--page-gutter), (100% - var(--content-max)) / 2);

    width: min(var(--content-max), 100% - var(--edge) - var(--window-buttons));
    margin-right: auto;
    margin-left: var(--edge);
  }

  .cap {
    padding: var(--space-2) 10px 5px;
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .row {
    display: grid;
    grid-template-columns: minmax(20px, auto) minmax(0, 1fr);
    align-content: center;
    align-items: start;
    gap: 2px 6px;
    width: 100%;
    min-height: var(--hit);
    padding: var(--space-2) 10px;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: var(--text-small);
    line-height: 1.4;
    text-align: left;
    cursor: pointer;
  }

  @media (hover: hover) {
    .row:hover {
      background: var(--hover);
    }
  }

  .row:focus-visible {
    outline: var(--focus-width) solid var(--focus-ring);
    outline-offset: -2px;
  }

  .row.at {
    background: var(--selected);
    color: var(--text-strong);
    box-shadow: var(--selection-shadow);
  }

  .row .k {
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: 20px;
    font-variant-numeric: tabular-nums;
  }

  .row .t {
    display: -webkit-box;
    min-width: 0;
    overflow: hidden;
    overflow-wrap: anywhere;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 1;
    line-clamp: 1;
  }

  .row mark {
    border-radius: 3px;
    background: var(--mark);
    color: inherit;
  }

  .none {
    padding: 14px 10px var(--space-4);
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  @media (max-width: 649px) {
    .top {
      width: 100%;
      padding: 0 var(--space-1) 0 var(--space-2);
    }

    .own .top {
      width: 100%;
      margin: 0;
      padding-right: var(--window-buttons);
    }

    .fld input {
      font-size: 16px;
    }

    .list {
      right: var(--space-2);
      left: var(--space-2);
      width: auto;
    }

    .row .t {
      -webkit-line-clamp: 2;
      line-clamp: 2;
    }
  }
</style>

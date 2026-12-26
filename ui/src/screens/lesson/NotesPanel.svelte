<script lang="ts">
  // Notes for the current thread: a non-modal panel over the right edge of the lesson. It stays
  // mounted while closed so the slide and fade can run in both directions and the same instance
  // follows the thread. Saving is debounced by the screen; this panel only reports input and the
  // quiet saving status.
  import { tick } from 'svelte'
  import { phraseOfLine } from '../../lib/bridge/webstore-search'
  import { t } from '../../lib/i18n'
  import { Button, IconButton } from '../../lib/ui'
  import { restoreFocus } from '../../lib/ui/focus'
  import { countCodePoints } from './find-text'
  import type { LessonThread } from './state.svelte'

  interface Props {
    open: boolean
    thread: LessonThread
    /** Title of the topic. */
    title: string
    /** The text changed: the screen saves it a moment later. */
    oninput: () => void
    onclose: () => void
    /** Attach the notes to the next message. */
    onattach: () => void
    /** Find the cursor's current line inside the conversation. */
    onfind?: (phrase: string) => void
  }

  let { open = $bindable(), thread, title, oninput, onclose, onattach, onfind }: Props = $props()

  const uid = $props.id()
  let aside: HTMLElement | undefined = $state()
  let heading: HTMLHeadingElement | undefined = $state()
  let input: HTMLTextAreaElement | undefined = $state()

  type Status = 'about' | 'saving' | 'saved'
  let status = $state<Status>('about')
  let timer: ReturnType<typeof setTimeout> | undefined
  /** The last value painted in the textarea, to tell outside additions from typing. */
  let shownNotes = ''
  let shownThread: LessonThread | undefined
  let typed = false
  let returnTo: Element | null = null
  let wasOpen = false
  let cursor = $state(0)

  function lineAt(text: string, pos: number): string {
    const clamped = Math.max(0, Math.min(pos, text.length))
    const start = text.lastIndexOf('\n', clamped - 1) + 1
    const nl = text.indexOf('\n', clamped)
    return text.slice(start, nl < 0 ? text.length : nl)
  }

  const cursorPhrase = $derived(phraseOfLine(lineAt(thread.notes, cursor)))
  const canFind = $derived(countCodePoints(cursorPhrase) >= 2)

  function syncCursor(el?: HTMLTextAreaElement) {
    const target = el ?? input
    cursor = target ? (target.selectionStart ?? target.value.length) : thread.notes.length
  }

  const statusText = $derived(
    status === 'saving' ? t('lesson.notes.saving') : status === 'saved' ? t('lesson.notes.savedNow') : t('lesson.notes.about'),
  )

  function clearTimer() {
    if (timer !== undefined) {
      clearTimeout(timer)
      timer = undefined
    }
  }

  function resetStatus() {
    clearTimer()
    status = 'about'
  }

  function requestClose() {
    open = false
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented) return
    e.preventDefault()
    e.stopPropagation()
    requestClose()
  }

  function handleInput(e: Event) {
    const el = e.currentTarget as HTMLTextAreaElement
    const value = el.value
    // Write the thread before oninput(): the screen reads thread.notes to schedule the save.
    if (value !== thread.notes) {
      typed = true
      thread.notes = value
    }
    syncCursor(el)
    clearTimer()
    status = 'saving'
    timer = setTimeout(() => {
      timer = undefined
      if (open) status = 'saved'
    }, 600)
    oninput()
  }

  // Open and close are handled before the DOM changes: on close the focus is still in the panel,
  // so we know whether the parent closed it under the learner's focus or elsewhere.
  $effect.pre(() => {
    if (open === wasOpen) return
    const opening = open
    wasOpen = open
    if (opening) {
      returnTo = document.activeElement
      resetStatus()
      typed = false
      cursor = thread.notes.length
      // The panel is still inert in this flush: focus once the update has removed it.
      void tick().then(() => {
        if (!open) return
        if (typeof matchMedia === 'function' && matchMedia('(pointer: coarse)').matches) {
          heading?.focus({ preventScroll: true })
          return
        }
        if (!input) return
        const end = input.value.length
        input.focus({ preventScroll: true })
        input.setSelectionRange(end, end)
        cursor = end
        input.scrollTop = input.scrollHeight
      })
    } else {
      clearTimer()
      if (aside?.contains(document.activeElement)) {
        // On a phone the page under the panel is still inert in this flush.
        const under = returnTo?.closest<HTMLElement>('[inert]')
        if (under) under.inert = false
        restoreFocus(returnTo)
      }
      onclose()
    }
  })

  // A new thread shows its own notes with a fresh status; outside text is painted at once.
  $effect(() => {
    const th = thread
    const notes = th.notes
    if (th !== shownThread) {
      shownThread = th
      shownNotes = notes
      cursor = notes.length
      typed = false
      clearTimer()
      status = 'about'
      return
    }
    if (notes === shownNotes) return
    const external = !typed
    typed = false
    shownNotes = notes
    if (!open || !external || !input) return
    // The learner was not typing in the field, so keep the new end of the notes in view.
    const el = input
    void tick().then(() => {
      if (open && input === el && document.activeElement !== el) el.scrollTop = el.scrollHeight
    })
  })

  $effect(() => () => clearTimer())
</script>

<!-- svelte-ignore a11y_no_redundant_roles (the complementary role is part of the panel contract) -->
<aside
  bind:this={aside}
  class="notes"
  role="complementary"
  aria-label={t('lesson.notes.title')}
  aria-hidden={!open}
  inert={!open}
  data-state={open ? 'open' : 'closed'}
  data-testid="notes-panel"
  {onkeydown}
>
  <header class="head">
    <div class="titles">
      <h2 bind:this={heading} tabindex="-1">{t('lesson.notes.title')}</h2>
      <p class="topic">{title}</p>
    </div>
    <IconButton icon="x" label={t('lesson.notes.close')} data-testid="notes-close" onclick={requestClose} />
  </header>

  <div class="body">
    <label class="label" for={uid}>{t('lesson.notes.label')}</label>
    <textarea
      id={uid}
      bind:this={input}
      class="input"
      value={thread.notes}
      placeholder={t('lesson.notes.placeholder')}
      data-testid="notes-input"
      oninput={handleInput}
      onclick={(e) => syncCursor(e.currentTarget)}
      onkeyup={(e) => syncCursor(e.currentTarget)}
      onselect={(e) => syncCursor(e.currentTarget)}
      onfocus={(e) => syncCursor(e.currentTarget)}
    ></textarea>
  </div>

  <footer class="foot">
    <p class="status" role="status" aria-live="polite">{statusText}</p>
    <div class="foot-actions">
      {#if onfind}
        <Button variant="quiet" size="sm" icon="search" disabled={!canFind} data-testid="notes-find" onclick={() => onfind(cursorPhrase)}>
          {t('lesson.notes.find')}
        </Button>
      {/if}
      <Button variant="secondary" icon="paperclip" disabled={!thread.notes.trim()} data-testid="notes-attach" onclick={onattach}>
        {t('lesson.notes.attach')}
      </Button>
    </div>
  </footer>
</aside>

<style>
  .notes {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    z-index: var(--z-drawer);
    display: flex;
    flex-direction: column;
    width: min(380px, 100%);
    min-height: 0;
    background: var(--surface);
    border-left: var(--border) solid var(--line-strong);
    box-shadow: var(--shadow-2);
    opacity: 0;
    transform: translateX(100%);
    pointer-events: none;
    transition:
      opacity var(--fade-panel-exit) var(--ease-move),
      transform var(--dur-panel-exit) var(--ease-move);
  }

  .notes[data-state='open'] {
    opacity: 1;
    transform: translateX(0);
    pointer-events: auto;
    transition:
      opacity var(--fade-panel) var(--ease-out),
      transform var(--dur-panel) var(--ease-spring);
  }

  .head {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-2) var(--space-3) var(--space-4);
    border-bottom: var(--border) solid var(--line);
  }

  .titles {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  h2 {
    color: var(--text-strong);
    font-size: var(--text-h3);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-tight);
  }

  .topic {
    overflow: hidden;
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: 1.35;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .body {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-2);
    min-height: 0;
    padding: var(--space-4);
  }

  .label {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .input {
    flex: 1;
    width: 100%;
    min-height: 0;
    padding: var(--space-3);
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
    background: var(--surface-sunken);
    color: var(--text);
    font-size: var(--text-small);
    line-height: var(--leading-body);
    resize: none;
  }

  .input::placeholder {
    color: var(--text-muted);
  }

  .foot {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2) var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-top: var(--border) solid var(--line);
  }

  .status {
    flex: 1 1 140px;
    min-width: 0;
    color: var(--text-muted);
    font-size: var(--text-meta);
    line-height: 1.4;
  }

  .foot-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  @media (max-width: 649px) {
    .notes {
      width: 100%;
    }
  }

  @media (pointer: coarse) {
    .foot :global(.btn) {
      min-height: var(--hit);
    }
  }

  /* Reduced motion keeps the short opacity fade only; the panel never starts offset. */
  @media (prefers-reduced-motion: reduce) {
    .notes,
    .notes[data-state='open'] {
      transform: none;
    }
  }
</style>

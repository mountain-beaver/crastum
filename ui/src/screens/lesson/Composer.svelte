<script lang="ts">
  // Composer (D-56, C5): draft, attachment, quiet tool pills (+, mode, model) and the round
  // Send/Stop button. Enter sends, Shift+Enter adds a line; while a model replies Send turns into
  // Stop and the learner can keep typing. On landscape phones and short screens the idle composer
  // collapses to one line; the tools come back while it has focus.
  import { t } from '../../lib/i18n'
  import { Icon, IconButton, toast } from '../../lib/ui'
  import PillMenu from './PillMenu.svelte'
  import type { ChatMode } from '../../lib/bridge/chat'
  import { reasonOf } from '../../lib/bridge/tutor'
  import { data } from '../../lib/data/app.svelte'
  import { tutor } from '../../lib/data/tutor.svelte'
  import { reasonLine } from '../../lib/data/tutor-text'
  import { optionsOf, STATUS_KEY } from '../../shell/model-switcher'
  import { excerptOf, readExcerpt, type Excerpt } from './attach-file'
  import { MAX_MESSAGE, type ChatPhase } from './chat.svelte'
  import type { LessonThread } from './state.svelte'

  interface Props {
    thread: LessonThread
    phase: ChatPhase
    /** Stop was pressed; the reply has not ended yet. */
    stopping: boolean
    onsend: () => void
    onstop: () => void
    onattach: (kind: 'graph' | 'notes') => void
    onmodels: () => void
    /** The learner chose how the tutor answers (kept on the thread by the screen). */
    onmode: (mode: ChatMode) => void
    /** A built-in topic: its model's values can be attached. */
    scene: boolean
    input?: HTMLTextAreaElement
  }

  let { thread, phase, stopping, onsend, onstop, onattach, onmodels, onmode, scene, input = $bindable() }: Props = $props()

  type MenuRow = { id: string; label: string; detail?: string; checked?: boolean }

  // Count code points as clip() does: an emoji pasted into the draft is one character to the model.
  const draftLength = $derived([...thread.draft].length)
  const left = $derived(MAX_MESSAGE - draftLength)
  const near = $derived(left <= 200)
  const over = $derived(left < 0)
  const canSend = $derived(phase === 'idle' && thread.draft.trim() !== '' && !over)

  const modeName = $derived(thread.mode === 'guided' ? t('lesson.composer.guided') : thread.mode === 'solo' ? t('lesson.composer.solo') : t('lesson.composer.explain'))
  const modeItems = $derived<MenuRow[]>([
    { id: 'explain', label: t('lesson.composer.explain'), detail: t('lesson.composer.explainDetail'), checked: thread.mode === 'explain' },
    { id: 'guided', label: t('lesson.composer.guided'), detail: t('lesson.composer.guidedDetail'), checked: thread.mode === 'guided' },
    { id: 'solo', label: t('lesson.composer.solo'), detail: t('lesson.composer.soloDetail'), checked: thread.mode === 'solo' },
  ])

  const nativeFiles = $derived(tutor.port?.host === 'native')
  const web = $derived(data.host === 'web')
  const modelName = $derived(tutor.active?.label ?? t('lesson.status.none'))
  /** The dot beside the name says its status by colour only; the accessible name says it in words. */
  const modelLabel = $derived(t('lesson.composer.model', { name: tutor.active ? `${modelName}, ${t(STATUS_KEY[tutor.statusOf()])}` : modelName }))
  const modelItems = $derived.by((): MenuRow[] => [
    ...optionsOf(tutor.config, (p) => tutor.statusOf(p)).map((o) => ({
      id: o.id,
      label: o.label,
      ...(o.model ? { detail: o.model } : {}),
      checked: o.active,
    })),
    { id: 'models', label: t('lesson.composer.tutorModels'), detail: t('lesson.composer.tutorModelsDetail') },
  ])

  const addItems = $derived.by((): MenuRow[] => {
    const rows: MenuRow[] = []
    if (scene) rows.push({ id: 'graph', label: t('lesson.composer.addGraph'), detail: t('lesson.composer.addGraphDetail') })
    rows.push({ id: 'notes', label: t('lesson.composer.addNotes'), detail: t('lesson.composer.addNotesDetail') })
    if (nativeFiles) {
      // A native PDF dialog and a browser file picker cannot be one action: two items, each named.
      rows.push({ id: 'pdf', label: t('library.importPdf'), detail: t('lesson.composer.addFileDetail') })
      rows.push({ id: 'file', label: t('library.import'), detail: t('lesson.composer.addFileDetail') })
    } else {
      rows.push({ id: 'file', label: t('lesson.composer.addFile'), detail: t('lesson.composer.addFileDetail') })
    }
    return rows
  })

  let addMenu: PillMenu | undefined = $state()
  let modeMenu: PillMenu | undefined = $state()
  let modelMenu: PillMenu | undefined = $state()
  let fileInput: HTMLInputElement | undefined = $state()
  /** The topic the file dialog was opened for; a late result still goes there. */
  let pendingThread: LessonThread | undefined

  // An open menu belongs to the topic it was opened on: switching topics closes it.
  let shownThread: string | undefined
  $effect(() => {
    const id = thread.id
    const changed = shownThread !== undefined && shownThread !== id
    shownThread = id
    if (!changed) return
    addMenu?.closeMenu()
    modeMenu?.closeMenu()
    modelMenu?.closeMenu()
  })

  function supportsFieldSizing(): boolean {
    return typeof CSS !== 'undefined' && typeof CSS.supports === 'function' && CSS.supports('field-sizing', 'content')
  }

  // Grows with the text up to six lines; CSS caps the height. Where the browser sizes the field
  // itself (field-sizing: content), the scrollHeight assignment is skipped and shrinking never jumps.
  $effect(() => {
    void thread.draft
    if (!input || supportsFieldSizing()) return
    input.style.height = 'auto'
    input.style.height = `${input.scrollHeight}px`
  })

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Enter' || e.shiftKey || e.isComposing || e.keyCode === 229) return
    e.preventDefault()
    if (phase !== 'idle') return
    if (canSend) onsend()
    else if (thread.attachment) input?.focus()
  }

  /** Opens the model menu (an error card's "Switch model"). */
  export function openModels() {
    if (modelMenu) modelMenu.openMenu()
    else onmodels()
  }

  function onadd(id: string) {
    if (id === 'graph') onattach('graph')
    else if (id === 'notes') onattach('notes')
    else if (id === 'pdf') void importPdf()
    else if (id === 'file') {
      pendingThread = thread
      fileInput?.click()
    }
  }

  function applyExcerpt(result: Excerpt, target: LessonThread) {
    if (!result.attachment) {
      toast.show(t('lesson.composer.fileFailed'), { tone: 'alert' })
      return
    }
    target.attachment = result.attachment
    if (result.cut) toast.show(t('lesson.composer.fileCut', { n: [...result.attachment.text].length }))
    if (thread === target) input?.focus()
  }

  async function importPdf() {
    const port = tutor.port
    if (!port || port.host !== 'native') return
    const target = thread
    try {
      const got = await port.pdfImport()
      if (!got) return
      const read = excerptOf(got.file_name, got.text)
      applyExcerpt({ ...read, cut: read.cut || got.truncated }, target)
    } catch {
      toast.show(t('lesson.composer.fileFailed'), { tone: 'alert' })
    }
  }

  async function onfile(e: Event) {
    const el = e.currentTarget as HTMLInputElement
    const file = el.files?.[0]
    el.value = ''
    if (!file) return
    const target = pendingThread ?? thread
    pendingThread = undefined
    try {
      applyExcerpt(await readExcerpt(file), target)
    } catch {
      toast.show(t('lesson.composer.fileFailed'), { tone: 'alert' })
    }
  }

  async function onmodel(id: string) {
    if (id === 'models') {
      onmodels()
      return
    }
    try {
      await tutor.setActive(id)
    } catch (e) {
      toast.show(reasonLine(reasonOf(e)), { tone: 'alert' })
    }
  }

  function onsendclick() {
    if (phase === 'idle') {
      if (canSend) onsend()
      else if (thread.attachment) input?.focus()
    } else if (!stopping) onstop()
  }
</script>

<div class="composer" data-testid="composer">
  <div class="attachment-wrap" class:show={thread.attachment !== null}>
    <div class="attachment-inner">
      {#if thread.attachment}
        {@const a = thread.attachment}
        <div class="attachment" data-testid="composer-attachment">
          <Icon name={a.kind === 'graph' ? 'chart-spline' : a.kind === 'notes' ? 'notebook-pen' : 'file-text'} />
          <span class="truncate" title={a.text.slice(0, 400)}>{a.label || a.text}</span>
          <IconButton
            icon="x"
            size="sm"
            label={t('lesson.composer.removeAttachment')}
            tip={false}
            onclick={() => {
              thread.attachment = null
              input?.focus()
            }}
          />
        </div>
      {/if}
    </div>
  </div>

  <textarea
    bind:this={input}
    bind:value={thread.draft}
    rows="1"
    aria-label={t('lesson.composer.label')}
    placeholder={scene ? t('lesson.composer.placeholder') : t('lesson.composer.placeholderOwn')}
    enterkeyhint="send"
    data-testid="composer-input"
    {onkeydown}
  ></textarea>

  <div class="tools">
    <PillMenu
      bind:this={addMenu}
      icon="plus"
      label={t('lesson.composer.add')}
      kind="action"
      testid="composer-add"
      items={addItems}
      onselect={onadd}
    />
    <PillMenu
      bind:this={modeMenu}
      text={modeName}
      name={t('lesson.composer.mode', { mode: modeName })}
      label={t('lesson.composer.mode', { mode: modeName })}
      kind="radio"
      testid="composer-mode"
      items={modeItems}
      onselect={(id) => onmode(id as ChatMode)}
    />
    {#if !web}
      <PillMenu
        bind:this={modelMenu}
        dot={tutor.statusOf()}
        text={modelName}
        name={modelLabel}
        label={modelLabel}
        kind="radio"
        testid="composer-model"
        items={modelItems}
        onselect={onmodel}
      />
    {/if}
    {#if near}
      <span class="counter" class:over data-testid="composer-counter">{over ? t('lesson.composer.over', { n: -left }) : t('lesson.composer.left', { n: left })}</span>
    {/if}
    <span class="sr-only" role="status">{over ? t('lesson.composer.tooLong') : ''}</span>
  </div>

  <div class="send">
    <button
      type="button"
      class="send-btn"
      class:stop={phase !== 'idle'}
      aria-label={phase === 'idle' ? t('lesson.composer.send') : t('lesson.composer.stop')}
      data-testid={phase === 'idle' ? 'composer-send' : 'composer-stop'}
      disabled={phase === 'idle' ? !canSend : stopping}
      onclick={onsendclick}
    >
      {#if phase === 'idle'}
        <Icon name="arrow-up" />
      {:else}
        <span class="stop-square" aria-hidden="true"></span>
      {/if}
    </button>
  </div>

  <input
    bind:this={fileInput}
    class="file-input"
    type="file"
    accept=".txt,.md,.markdown,.csv,.tex,.json,text/*"
    aria-label={t('lesson.composer.addFile')}
    tabindex="-1"
    onchange={onfile}
  />
</div>

<style>
  .composer {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    grid-template-areas:
      'att att'
      'input input'
      'tools send';
    align-items: center;
    padding: var(--space-2) var(--space-2) var(--space-2) var(--space-3);
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-2xl);
    background: var(--surface);
    box-shadow: var(--shadow-1);
    transition: border-color var(--dur-fast) var(--ease-out);
  }

  .composer:focus-within {
    border-color: var(--control-border-strong);
  }

  .composer:has(textarea:focus-visible) {
    outline: var(--focus-width) solid var(--focus-ring);
    outline-offset: 1px;
  }

  .attachment-wrap {
    grid-area: att;
    display: grid;
    grid-template-rows: 0fr;
    opacity: 0;
    transition:
      grid-template-rows var(--dur-panel) var(--ease-spring),
      opacity var(--fade-panel) var(--ease-out);
  }

  .attachment-wrap.show {
    grid-template-rows: 1fr;
    opacity: 1;
  }

  .attachment-inner {
    min-height: 0;
    overflow: hidden;
  }

  .attachment {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 100%;
    margin: 2px 0 4px;
    padding: 0 2px 0 8px;
    border-radius: var(--radius-sm);
    background: var(--accent-soft);
    color: var(--accent-text);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
  }

  .attachment .truncate {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .attachment :global(.icon) {
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  textarea {
    field-sizing: content;
    grid-area: input;
    display: block;
    width: 100%;
    min-height: 40px;
    max-height: calc(6 * 1.5em + 16px);
    padding: var(--space-2) var(--space-1);
    border: 0;
    background: transparent;
    color: var(--text);
    font-family: inherit;
    font-size: var(--text-body);
    line-height: 1.5;
    resize: none;
    overflow-x: hidden;
    overflow-y: auto;
  }

  textarea::placeholder {
    color: var(--text-muted);
    opacity: 1;
  }

  textarea:focus-visible {
    outline: none;
  }

  .tools {
    grid-area: tools;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1);
    min-width: 0;
    padding-top: var(--space-1);
  }

  .counter {
    margin-left: auto;
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .counter.over {
    color: var(--danger);
  }

  .send {
    grid-area: send;
    align-self: end;
  }

  .send-btn {
    display: grid;
    place-items: center;
    flex: none;
    width: var(--hit);
    height: var(--hit);
    padding: 0;
    border: 0;
    border-radius: var(--radius-pill);
    background: var(--primary);
    color: var(--on-primary);
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out),
      transform var(--dur-fast) var(--ease-out);
  }

  .send-btn:not(:disabled):active {
    transform: scale(0.98);
  }

  .send-btn :global(.icon) {
    width: var(--icon);
    height: var(--icon);
  }

  .send-btn:disabled {
    opacity: 1;
    background: var(--selected);
    color: var(--text-muted);
    cursor: default;
  }

  .send-btn.stop {
    background: var(--selected);
    color: var(--text);
  }

  .send-btn.stop:disabled {
    opacity: 0.55;
  }

  .stop-square {
    width: 10px;
    height: 10px;
    border-radius: 2px;
    background: currentColor;
  }

  .file-input {
    display: none;
  }

  @media (hover: hover) {
    .send-btn:not(:disabled):not(.stop):hover {
      background: var(--primary-hover);
      color: var(--on-primary);
    }

    .send-btn.stop:not(:disabled):hover {
      background: var(--pressed);
      color: var(--text);
    }
  }

  @media (pointer: coarse) {
    textarea {
      min-height: var(--hit);
    }
  }

  /* Phones: Send beside the draft, so the tools have the full width. */
  @media (max-width: 649px) {
    .composer {
      grid-template-areas:
        'att att'
        'input send'
        'tools tools';
      padding-left: var(--space-2);
    }

    textarea {
      padding-left: var(--space-2);
    }

    .send {
      align-self: center;
    }
  }

  /* Landscape phones and short screens: the idle composer is one line; the tools return while
     the composer has focus (D-56). */
  @media (max-height: 600px) {
    .composer {
      grid-template-areas:
        'att att'
        'input send'
        'tools tools';
      padding-top: var(--space-1);
      padding-bottom: var(--space-1);
    }

    .send {
      align-self: center;
    }

    .composer:not(:focus-within) .tools {
      display: none;
    }

    .tools {
      padding: var(--space-1) 0 var(--space-1);
    }
  }
</style>

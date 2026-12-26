<script lang="ts">
  // The question field on Start: one filled bar with the text and Send, and a quiet line under it
  // with the attachment, how the tutor answers and which model is active. Enter sends, Shift Enter
  // makes a new line.
  import { MAX_PROMPT, type StartMode } from '../../lib/data/initial-prompt'
  import ModelSwitcher from '../../shell/ModelSwitcher.svelte'
  import { t } from '../../lib/i18n'
  import { Icon, IconButton } from '../../lib/ui'
  import PillMenu from '../lesson/PillMenu.svelte'

  interface Props {
    value: string
    mode: StartMode
    onmode: (mode: StartMode) => void
    /** Id of the visible question that labels the field. */
    labelledby: string
    onsubmit: () => void
    input?: HTMLTextAreaElement
    /** A place page words its own; Start keeps the default. */
    placeholder?: string
  }

  let { value = $bindable(), mode, onmode, labelledby, onsubmit, input = $bindable(), placeholder = t('lesson.start.placeholder') }: Props = $props()

  const uid = $props.id()
  const modes = $derived([
    { id: 'explain', label: t('lesson.start.mode.explain'), detail: t('lesson.start.mode.explainDetail'), checked: mode === 'explain' },
    { id: 'guided', label: t('lesson.start.mode.guided'), detail: t('lesson.start.mode.guidedDetail'), checked: mode === 'guided' },
  ])

  let file: HTMLInputElement
  let failed = $state(false)

  // Nothing is cut: a longer question stays in the field, with the count and why it waits.
  const left = $derived(MAX_PROMPT - [...value].length)
  const over = $derived(left < 0)

  function send() {
    if (!over) onsubmit()
  }

  async function insert() {
    const source = file.files?.[0]
    if (!source) return
    file.value = ''
    failed = false
    try {
      if (source.size > 4 * MAX_PROMPT) throw new RangeError()
      const text = await source.text()
      const next = [value, text].filter(Boolean).join('\n')
      if (!text.trim() || text.includes('\0') || next.length > MAX_PROMPT) throw new RangeError()
      value = next
      input?.focus()
    } catch {
      failed = true
    }
  }

  /** The text wraps anew when the field changes width. */
  let width = $state(0)

  // Grows with the text; CSS caps the height. An empty field is as tall as its placeholder, which
  // wraps on a narrow screen: not every engine counts it, so it is measured as text.
  $effect(() => {
    void width
    if (!input) return
    const empty = !value
    if (empty) input.value = placeholder
    input.style.setProperty('height', 'auto')
    input.style.setProperty('height', `${input.scrollHeight}px`)
    if (empty) input.value = ''
  })

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault()
      send()
    }
  }

  function submit(e: SubmitEvent) {
    e.preventDefault()
    send()
  }
</script>

<form class="ask" data-testid="start-form" onsubmit={submit}>
  <div class="field">
    <textarea
      bind:this={input}
      bind:clientWidth={width}
      bind:value
      rows="1"
      aria-labelledby={labelledby}
      aria-describedby="{uid}-hint"
      {placeholder}
      autocomplete="off"
      spellcheck="true"
      enterkeyhint="send"
      data-testid="start-input"
      {onkeydown}
    ></textarea>
    <button type="submit" class="send" aria-label={t('lesson.start.submit')} disabled={!value.trim() || over} data-testid="start-submit">
      <Icon name="arrow-up" />
    </button>
  </div>
  <div class="tools">
    <input hidden type="file" accept=".txt,.md,.csv,text/plain" bind:this={file} onchange={insert} />
    <IconButton icon="plus" label={t('lesson.start.attach')} onclick={() => file.click()} />
    <span class="sr-only" id="{uid}-hint" data-testid="start-hint">{t('lesson.start.hint')}</span>
    <PillMenu
      icon={mode === 'guided' ? 'compass' : 'lightbulb'}
      text={t(`lesson.start.mode.${mode}`)}
      label={t('lesson.start.mode.label')}
      items={modes}
      kind="radio"
      onselect={(id) => onmode(id === 'guided' ? 'guided' : 'explain')}
      testid="start-mode"
    />
    <div class="model" data-testid="start-model"><ModelSwitcher composer onnavigate={() => {}} /></div>
  </div>
  {#if left <= 200}
    <span class="counter" class:over data-testid="start-counter">{over ? t('lesson.composer.over', { n: -left }) : t('lesson.composer.left', { n: left })}</span>
  {/if}
  <span class="sr-only" role="status">{over ? t('lesson.composer.tooLong') : ''}</span>
  {#if failed}<p role="alert">{t('lesson.start.failed')}</p>{/if}
</form>

<style>
  .ask {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  /* One filled bar: the text and Send. */
  .field {
    display: flex;
    align-items: flex-end;
    gap: var(--space-3);
    min-height: 64px;
    padding: 10px 10px 10px var(--space-5);
    border-radius: var(--radius-xl);
    background: var(--surface);
    box-shadow: inset 0 0 0 var(--border) transparent;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      box-shadow var(--dur-fast) var(--ease-out);
  }

  /* While it takes text the bar is a step lighter, with the caret and a soft edge. */
  .field:has(textarea:focus-visible) {
    background: var(--hover);
    box-shadow: inset 0 0 0 var(--border) var(--line-strong);
  }

  textarea {
    flex: 1;
    min-width: 0;
    min-height: 44px;
    max-height: calc(8 * 26px + 18px);
    padding: 9px 0;
    border: 0;
    background: transparent;
    color: var(--text-strong);
    font-size: 17px;
    line-height: 26px;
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

  .send {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    height: 44px;
    padding: 0;
    border: 0;
    border-radius: var(--radius-md);
    background: var(--primary);
    color: var(--on-primary);
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      transform var(--dur-fast) var(--ease-out);
  }

  /* A rule of another screen colours every icon muted; this one takes the colour of its button. */
  .send > :global(.icon) {
    color: inherit;
  }

  .send:active:not(:disabled) {
    transform: scale(0.95);
  }

  .send:disabled {
    background: var(--selected);
    color: var(--text-muted);
    cursor: default;
  }

  /* How it answers and who answers: a quiet line under the bar, not a second box. */
  .tools {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    column-gap: var(--space-2);
    margin-inline: calc(-1 * var(--space-2));
    color: var(--text-muted);
  }

  .tools :global(.pill),
  .model :global(.trigger) {
    color: var(--text-muted);
    font-size: 13px;
  }

  .model { min-width: 0; max-width: 100%; display: flex; }
  p { color: var(--danger); font-size: var(--text-meta); }
  .counter { color: var(--text-muted); font-size: var(--text-meta); }
  .counter.over { color: var(--danger); }

  @media (pointer: coarse) {
    .model {
      min-height: var(--hit);
    }
  }

  @media (hover: hover) {
    .send:hover:not(:disabled) {
      background: var(--primary-hover);
    }
  }
</style>

<script lang="ts">
  // The question field on Start, built like the chat composer: the text, then one row with how the
  // tutor answers, which model is active, and Send. Enter sends, Shift Enter makes a new line.
  import { MAX_PROMPT, type StartMode } from '../../lib/data/initial-prompt'
  import { tutor } from '../../lib/data/tutor.svelte'
  import { t } from '../../lib/i18n'
  import { STATUS_KEY } from '../../shell/model-switcher'
  import { router } from '../../lib/router/router.svelte'
  import { Icon } from '../../lib/ui'
  import PillMenu from '../lesson/PillMenu.svelte'

  interface Props {
    value: string
    mode: StartMode
    onmode: (mode: StartMode) => void
    /** Id of the visible question that labels the field. */
    labelledby: string
    onsubmit: () => void
    input?: HTMLTextAreaElement
  }

  let { value = $bindable(), mode, onmode, labelledby, onsubmit, input = $bindable() }: Props = $props()

  const uid = $props.id()
  const modes = $derived([
    { id: 'explain', label: t('lesson.start.mode.explain'), detail: t('lesson.start.mode.explainDetail'), checked: mode === 'explain' },
    { id: 'guided', label: t('lesson.start.mode.guided'), detail: t('lesson.start.mode.guidedDetail'), checked: mode === 'guided' },
  ])

  const modelName = $derived(tutor.active?.label ?? t('shell.model.local'))

  // Grows with the text; CSS caps the height.
  $effect(() => {
    void value
    if (!input) return
    input.style.setProperty('height', 'auto')
    input.style.setProperty('height', `${input.scrollHeight}px`)
  })

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault()
      onsubmit()
    }
  }

  function submit(e: SubmitEvent) {
    e.preventDefault()
    onsubmit()
  }
</script>

<form class="ask" data-testid="start-form" onsubmit={submit}>
  <textarea
    bind:this={input}
    bind:value
    rows="2"
    aria-labelledby={labelledby}
    aria-describedby="{uid}-hint"
    placeholder={t('lesson.start.placeholder')}
    autocomplete="off"
    maxlength={MAX_PROMPT}
    spellcheck="true"
    enterkeyhint="send"
    data-testid="start-input"
    {onkeydown}
  ></textarea>
  <div class="bar">
    <PillMenu
      icon={mode === 'guided' ? 'compass' : 'lightbulb'}
      text={t(`lesson.start.mode.${mode}`)}
      label={t('lesson.start.mode.label')}
      items={modes}
      kind="radio"
      onselect={(id) => onmode(id === 'guided' ? 'guided' : 'explain')}
      testid="start-mode"
    />
    <span class="hint" id="{uid}-hint" data-testid="start-hint">{t('lesson.start.hint')}</span>
    {#if tutor.ready}
      <button
        type="button"
        class="model"
        aria-label={t('lesson.start.model', { name: modelName, status: t(STATUS_KEY[tutor.statusOf()]) })}
        data-testid="start-model"
        onclick={() => router.go('settings', 'models')}
      >
        <span class="dot {tutor.statusOf()}" aria-hidden="true"></span><span class="truncate">{modelName}</span>
      </button>
    {/if}
    <button type="submit" class="send" aria-label={t('lesson.start.submit')} disabled={!value.trim()} data-testid="start-submit">
      <Icon name="arrow-up" />
    </button>
  </div>
</form>

<style>
  .ask {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-4) var(--space-3) var(--space-3) var(--space-4);
    border: var(--border) solid var(--control-border);
    border-radius: 18px;
    background: var(--surface);
    box-shadow: var(--shadow-1);
    transition: border-color var(--dur-fast) var(--ease-out);
  }

  .ask:focus-within {
    border-color: var(--control-border-strong);
  }

  .ask:has(textarea:focus-visible) {
    border-color: var(--focus-ring);
    outline: var(--border) solid var(--focus-ring);
  }

  textarea {
    width: 100%;
    max-height: calc(8 * 1.5em);
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--text-strong);
    font-size: 17px;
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

  .bar {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  .hint {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--text-muted);
    font-size: var(--text-meta);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .model {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    max-width: 200px;
    min-height: 28px;
    padding: 0 var(--space-2);
    border: 0;
    border-radius: var(--radius-pill);
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-meta);
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }

  .dot {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--success);
  }

  .dot.attention,
  .dot.signIn,
  .dot.failed {
    background: var(--warning);
  }

  .dot.local {
    background: var(--text-muted);
  }

  .send {
    display: grid;
    flex: none;
    place-items: center;
    width: 34px;
    height: 34px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: var(--primary);
    color: var(--on-primary);
    cursor: pointer;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      opacity var(--dur-fast) var(--ease-out);
  }

  .send:disabled {
    background: var(--selected);
    color: var(--text-muted);
    cursor: default;
  }

  @media (pointer: coarse) {
    .model {
      min-height: var(--hit);
    }

    .send {
      width: var(--hit);
      height: var(--hit);
    }
  }

  @media (max-width: 480px) {
    /* The mode, the model and Send need the row. */
    .hint {
      display: none;
    }

    .model {
      margin-left: auto;
    }
  }

  @media (hover: hover) {
    .model:hover {
      background: var(--hover);
      color: var(--text);
    }

    .send:hover:not(:disabled) {
      background: var(--primary-hover);
    }
  }
</style>

<script lang="ts">
  // A typed answer. With one gap in the prompt the field stands inside the sentence; else it is
  // an ordinary field under the question. Below: what to write (`say`), the German letters, and
  // the note on a close answer that was not taken as an attempt. It only collects the text.
  import { tick, untrack } from 'svelte'
  import type { InputSpec, NotAskedDetail } from '../../lib/bridge/wire'
  import type { AnswerDraft } from '../../lib/data/answer'
  import { t } from '../../lib/i18n'
  import { Icon } from '../../lib/ui'
  import NearNote from './NearNote.svelte'
  import { LETTERS, gapChars, insertAt, isGerman, letterOf, splitGap } from './typed'

  interface Props {
    spec: Extract<InputSpec, { kind: 'text' }>
    draft: AnswerDraft
    /** The task's sentence, when this component may put the field into its gap. */
    prompt?: string
    /** Id of the sentence, so the screen can name and focus it. */
    promptId?: string
    sentenceTestid?: string
    /** A long sentence is set in the smaller task size. */
    long?: boolean
    settled?: boolean
    disabled?: boolean
    invalid?: boolean
    near?: NotAskedDetail['why'] | null
    labelledby: string
    describedby?: string
    fieldId?: string
    placeholder?: string
    enterkeyhint?: 'next' | 'done' | 'go'
    onsubmit?: () => void
    oninput?: () => void
    field?: HTMLInputElement
  }

  let {
    spec,
    draft,
    prompt,
    promptId,
    sentenceTestid,
    long = false,
    settled = false,
    disabled = false,
    invalid = false,
    near = null,
    labelledby,
    describedby,
    fieldId,
    placeholder,
    enterkeyhint,
    onsubmit,
    oninput,
    field = $bindable(),
  }: Props = $props()

  const uid = $props.id()
  const gap = $derived(prompt === undefined ? null : splitGap(prompt))
  const german = $derived(isGerman(spec.lang))

  /** Shift on the keyboard, or the Shift key of the row (for touch), held for one letter. */
  let held = $state(false)
  let latched = $state(false)
  const shifted = $derived(held || latched)

  // A close answer: the learner goes on in the field, with the text still in it.
  $effect(() => {
    if (near) untrack(() => field?.focus())
  })

  async function insert(letter: string, shiftKey: boolean) {
    const el = field
    if (!el || disabled || settled) return
    const out = insertAt(draft.text, el.selectionStart ?? draft.text.length, el.selectionEnd ?? draft.text.length, letterOf(letter, shifted || shiftKey))
    draft.text = out.text
    latched = false
    oninput?.()
    await tick()
    el.focus()
    el.setSelectionRange(out.caret, out.caret)
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.isComposing) {
      e.preventDefault()
      onsubmit?.()
    }
  }

  /** A pointer on a key of the row must not take the focus (and a phone's keyboard) from the field. */
  const keep = (e: Event) => e.preventDefault()
</script>

<svelte:window onkeydown={(e) => (held = e.shiftKey)} onkeyup={(e) => (held = e.shiftKey)} onblur={() => (held = false)} />

{#snippet input()}<input
    bind:this={field}
    bind:value={draft.text}
    id={fieldId}
    type="text"
    maxlength="200"
    lang={spec.lang ?? undefined}
    autocomplete="off"
    autocapitalize="none"
    autocorrect="off"
    spellcheck="false"
    {enterkeyhint}
    {placeholder}
    style:--chars={gap ? gapChars(draft.text) : null}
    aria-label={gap ? t('lesson.answer.gapLabel') : undefined}
    aria-labelledby={gap || fieldId ? undefined : labelledby}
    aria-describedby={[gap ? `${uid}-read` : '', `${uid}-say`, describedby].filter(Boolean).join(' ')}
    aria-invalid={invalid}
    readonly={settled || disabled}
    data-testid="answer-input"
    {onkeydown}
    oninput={() => oninput?.()}
  />{/snippet}

<div class="typed">
  {#if gap}
    <!-- The sentence as one hears it, for the field's description. -->
    <span id="{uid}-read" hidden>{gap.before}{t('lesson.answer.blank')}{gap.after}</span>
    <p class="sentence" class:long id={promptId} tabindex="-1" data-testid={sentenceTestid}>{gap.before}{@render input()}{gap.after}</p>
  {:else}
    <div class="plain">{@render input()}</div>
  {/if}

  <p class="say" id="{uid}-say">{t('lesson.answer.say')} <strong>{spec.say}</strong></p>

  {#if german && !settled}
    <div class="keys" role="group" aria-label={t('lesson.answer.keys')} data-testid="letter-keys">
      {#each LETTERS as letter (letter)}
        <button
          type="button"
          lang="de"
          aria-label={t('lesson.answer.insert', { letter: letterOf(letter, shifted) })}
          aria-disabled={disabled ? 'true' : undefined}
          data-testid="letter-key"
          onpointerdown={keep}
          onmousedown={keep}
          onclick={(e) => void insert(letter, e.shiftKey)}>{letterOf(letter, shifted)}</button
        >
      {/each}
      <button
        type="button"
        aria-label={t('lesson.answer.capital')}
        aria-pressed={shifted}
        data-testid="letter-shift"
        onpointerdown={keep}
        onmousedown={keep}
        onclick={() => (latched = !latched)}><Icon name="arrow-up" /></button
      >
    </div>
  {/if}

  <NearNote why={near} say={spec.say} />
</div>

<style>
  .typed {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 0;
  }

  /* The sentence is the task's prompt: the type of the prompt, with room for the field. */
  .sentence {
    color: var(--text-strong);
    font-size: var(--text-task);
    font-weight: var(--weight-semibold);
    line-height: 2.1;
    letter-spacing: var(--tracking-h2);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .sentence.long {
    font-size: var(--text-lead);
    font-weight: var(--weight-medium);
    letter-spacing: var(--tracking-body);
  }

  .sentence:focus-visible {
    outline-offset: 4px;
    border-radius: var(--radius-sm);
  }

  input {
    box-sizing: border-box;
    min-width: 0;
    min-height: var(--control-h);
    padding: 0 var(--space-3);
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text-strong);
    font: inherit;
    font-size: var(--text-body);
  }

  .sentence input {
    width: calc(var(--chars) * 1.1ch + 2 * var(--space-2));
    max-width: 100%;
    padding: 0 var(--space-2);
    font-size: inherit;
    line-height: var(--leading-tight);
    text-align: center;
    vertical-align: baseline;
  }

  .plain {
    display: flex;
    max-width: 480px;
  }

  .plain input {
    flex: 1;
  }

  input::placeholder {
    color: var(--text-muted);
  }

  input[aria-invalid='true'] {
    border-color: var(--control-border-strong);
  }

  input[readonly] {
    background: var(--surface-sunken);
  }

  @media (pointer: coarse) {
    .plain input {
      font-size: 16px;
    }
  }

  @media (hover: hover) {
    input:hover {
      border-color: var(--control-border-strong);
    }
  }

  .say {
    color: var(--text-muted);
    font-size: var(--text-small);
    overflow-wrap: anywhere;
  }

  .say strong {
    color: var(--text);
    font-weight: var(--weight-semibold);
  }

  .keys {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .keys button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: var(--hit);
    min-height: var(--hit);
    padding: 0 var(--space-2);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
    color: var(--text-strong);
    font: inherit;
    font-size: var(--text-body);
    cursor: pointer;
  }

  .keys button[aria-pressed='true'] {
    border-color: var(--line-strong);
    background: var(--accent-soft);
    color: var(--accent-text);
  }

  .keys button[aria-disabled='true'] {
    opacity: 0.45;
    cursor: default;
  }

  /* A narrow window is a phone's width: full touch targets there with any pointer. */
  @media (max-width: 649px) {
    .keys button {
      min-width: 44px;
      min-height: 44px;
    }
  }
</style>

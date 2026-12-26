<script lang="ts">
  // Answer controls rendered from the core's InputSpec (SessionView.input, ItemView.input):
  // chips for one choice and true/false, toggle chips for several, a reorderable list for a
  // sequence, a text field for numbers and expressions. Scene answers are set in the scene
  // itself. The controls only collect the answer; the core grades it.
  import { stripMarks } from '../../lib/ui/meaning'
  import type { Answer, InputSpec, NotAskedDetail } from '../../lib/bridge/wire'
  import type { AnswerDraft } from '../../lib/data/answer'
  import { toggleSign } from '../../lib/data/numbers'
  import { t } from '../../lib/i18n'
  import { Button, Chip, IconButton } from '../../lib/ui'
  import NearNote from './NearNote.svelte'
  import TextAnswer from './TextAnswer.svelte'
  import { tick, untrack } from 'svelte'

  interface Props {
    spec: InputSpec
    draft: AnswerDraft
    /** One click answers (lesson chips); otherwise a click only selects (exam). */
    immediate?: boolean
    /** Chip state after grading, by option key (lesson). */
    chipState?: (key: string) => 'idle' | 'correct' | 'wrong'
    /** Answered: chips stay focusable but do nothing (I1). */
    settled?: boolean
    /** Hide choice options until the learner asks to see them (active recall first). */
    hold?: boolean
    /** Whether held options have been opened for the current task. */
    shown?: boolean
    disabled?: boolean
    /** The last answer could not be read (aria-invalid on the field). */
    invalid?: boolean
    /** Labels the choice groups; the text field too, unless it has its own `<label for={fieldId}>`. */
    labelledby: string
    describedby?: string
    /** Id of the text field when a `<label for>` names it (the exam's "Your answer"). */
    fieldId?: string
    /** Name of the sign key (the exam keeps its D2 wording). */
    signLabel?: string
    placeholder?: string
    /** Return key label on touch keyboards. */
    enterkeyhint?: 'next' | 'done' | 'go'

    onanswer?: (answer: Answer) => void
    /** Enter in a text field. */
    onsubmit?: () => void
    oninput?: () => void
    field?: HTMLInputElement

    // Typed text only (TextAnswer): the sentence with its gap and the note on a close answer.
    prompt?: string
    promptId?: string
    sentenceTestid?: string
    long?: boolean
    near?: NotAskedDetail['why'] | null
  }

  let {
    spec,
    draft,
    immediate = false,
    chipState = () => 'idle',
    settled = false,
    hold = false,
    shown = $bindable(false),
    disabled = false,
    invalid = false,
    labelledby,
    describedby,
    fieldId,
    signLabel,
    placeholder,
    enterkeyhint,
    onanswer,
    onsubmit,
    oninput,
    field = $bindable(),
    prompt,
    promptId,
    sentenceTestid,
    long,
    near,
  }: Props = $props()

  const uid = $props.id()
  let choicesEl: HTMLDivElement | undefined = $state()

  const hidden = $derived(spec.kind === 'choice' && hold && !shown && !settled)

  async function openOptions() {
    if (disabled) return
    shown = true
    await tick()
    choicesEl?.querySelector<HTMLButtonElement>('[data-testid=choice]')?.focus()
  }

  interface Opt {
    key: string
    text: string
    answer: Answer
  }

  // An answer control always comes before the answer: the words of the marks only (D-117).
  const single: Opt[] = $derived.by(() => {
    if (spec.kind === 'choice') return spec.options.map((o) => ({ key: o.key, text: stripMarks(o.text), answer: { kind: 'choice', key: o.key } }))
    if (spec.kind === 'choice_index')
      return Array.from({ length: spec.options }, (_, i) => ({ key: String(i), text: t('lesson.answer.option', { n: i + 1 }), answer: { kind: 'choice', index: i } }))
    if (spec.kind === 'boolean')
      return [
        { key: 'true', text: t('common.answer.true'), answer: { kind: 'boolean', value: true } },
        { key: 'false', text: t('common.answer.false'), answer: { kind: 'boolean', value: false } },
      ]
    return []
  })

  function selectedKey(): string | null {
    return spec.kind === 'boolean' ? (draft.bool === null ? null : String(draft.bool)) : draft.key
  }

  function pick(o: Opt) {
    if (settled || disabled) return
    if (spec.kind === 'boolean') draft.bool = o.key === 'true'
    else draft.key = o.key
    oninput?.()
    if (immediate) onanswer?.(o.answer)
  }

  function stateOf(o: Opt): 'idle' | 'selected' | 'correct' | 'wrong' {
    const s = chipState(o.key)
    if (s !== 'idle') return s
    return !immediate && selectedKey() === o.key ? 'selected' : 'idle'
  }

  function toggle(key: string) {
    if (disabled) return
    draft.keys = draft.keys.includes(key) ? draft.keys.filter((k) => k !== key) : [...draft.keys, key]
    oninput?.()
  }

  let moved: string | null = null

  function move(i: number, by: -1 | 1) {
    const j = i + by
    if (disabled || j < 0 || j >= draft.order.length) return
    const order = [...draft.order]
    ;[order[i], order[j]] = [order[j], order[i]]
    moved = order[j]
    draft.order = order
    oninput?.()
    // Focus follows the item that moved, on the same button where it still exists.
    queueMicrotask(() => {
      const row = document.querySelector<HTMLElement>(`#${uid}-seq [data-key="${moved}"]`)
      const btn = row?.querySelector<HTMLButtonElement>(by < 0 ? '[data-move=up]:not([disabled])' : '[data-move=down]:not([disabled])')
      ;(btn ?? row?.querySelector<HTMLButtonElement>('button:not([disabled])'))?.focus()
    })
  }

  const textual = $derived(spec.kind === 'numeric' || spec.kind === 'integer' || spec.kind === 'expression')
  // A form that was not taken: the learner goes on in the field, with the text still in it.
  $effect(() => {
    if (near && textual) untrack(() => field?.focus())
  })

  const itemText = (key: string) => stripMarks(spec.kind === 'sequence' ? (spec.items.find((x) => x.key === key)?.text ?? key) : key)

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.isComposing) {
      e.preventDefault()
      onsubmit?.()
    }
  }
</script>

{#if single.length}
  {#if hidden}
    <Button
      variant="quiet"
      block
      class="options-open"
      {disabled}
      aria-describedby={describedby}
      data-testid="options-open"
      onclick={() => void openOptions()}
    >{t('practice.options.open')}</Button>
  {:else}
    <div class="choices" role="group" aria-labelledby={labelledby} data-testid="choices" bind:this={choicesEl}>
      {#each single as o (o.key)}
        <Chip
          state={stateOf(o)}
          class={settled && chipState(o.key) !== 'correct' ? 'settled' : ''}
          aria-disabled={settled || disabled ? 'true' : undefined}
          aria-pressed={immediate ? undefined : selectedKey() === o.key}
          aria-describedby={describedby}
          data-testid="choice"
          data-key={o.key}
          onclick={() => pick(o)}>{o.text}</Chip
        >
      {/each}
    </div>
  {/if}
{:else if spec.kind === 'multi_select'}
  <div class="choices" role="group" aria-labelledby={labelledby} aria-describedby="{uid}-multi" data-testid="options">
    {#each spec.options as o (o.key)}
      <Chip
        toggle
        state={draft.keys.includes(o.key) ? 'selected' : 'idle'}
        aria-disabled={settled || disabled ? 'true' : undefined}
        data-testid="option"
        data-key={o.key}
        onclick={() => !settled && toggle(o.key)}>{stripMarks(o.text)}</Chip
      >
    {/each}
  </div>
  <p class="aside" id="{uid}-multi">{t('lesson.answer.multi')}</p>
{:else if spec.kind === 'sequence'}
  <ol class="sequence" id="{uid}-seq" aria-labelledby={labelledby} data-testid="sequence">
    {#each draft.order as key, i (key)}
      <li class="seq-item" data-key={key} data-testid="sequence-item">
        <span class="seq-n" aria-hidden="true">{i + 1}</span>
        <span class="seq-text">{itemText(key)}</span>
        <IconButton
          icon="chevron-up"
          size="sm"
          label={t('lesson.answer.moveUp', { item: itemText(key) })}
          disabled={settled || disabled || i === 0}
          data-move="up"
          onclick={() => move(i, -1)}
        />
        <IconButton
          icon="chevron-down"
          size="sm"
          label={t('lesson.answer.moveDown', { item: itemText(key) })}
          disabled={settled || disabled || i === draft.order.length - 1}
          data-move="down"
          onclick={() => move(i, 1)}
        />
      </li>
    {/each}
  </ol>
{:else if spec.kind === 'text'}
  <TextAnswer
    {spec}
    {draft}
    prompt={prompt === undefined ? undefined : stripMarks(prompt)}
    {promptId}
    {sentenceTestid}
    {long}
    {settled}
    {disabled}
    {invalid}
    {near}
    {labelledby}
    {describedby}
    {fieldId}
    {placeholder}
    {enterkeyhint}
    {onsubmit}
    {oninput}
    bind:field
  />
{:else if textual}
  <div class="field" class:expr={spec.kind === 'expression'}>
    <input
      bind:this={field}
      bind:value={draft.text}
      id={fieldId}
      type="text"
      maxlength="200"
      {enterkeyhint}
      inputmode={spec.kind === 'expression' ? 'text' : spec.kind === 'integer' ? 'numeric' : 'decimal'}
      autocomplete="off"
      autocapitalize="off"
      spellcheck="false"
      aria-labelledby={fieldId ? undefined : labelledby}
      aria-describedby={[describedby, spec.kind === 'expression' || (spec.kind === 'numeric' && spec.unit) ? `${uid}-aside` : '']
        .filter(Boolean)
        .join(' ') || undefined}
      readonly={settled || disabled}
      aria-invalid={invalid}
      placeholder={placeholder ?? t(spec.kind === 'expression' ? 'lesson.answer.exprPlaceholder' : 'lesson.answer.placeholder')}
      data-testid="answer-input"
      {onkeydown}
      oninput={() => oninput?.()}
    />
    {#if spec.kind !== 'expression' && !settled}
      <Button
        class="sign"
        aria-label={signLabel ?? t('lesson.answer.sign')}
        {disabled}
        onclick={() => {
          draft.text = toggleSign(draft.text)
          oninput?.()
          field?.focus()
        }}>−</Button
      >
    {/if}
  </div>
  {#if spec.kind === 'expression'}
    <p class="aside" id="{uid}-aside">{t('lesson.answer.vars', { vars: spec.vars.join(', ') })}</p>
  {:else if spec.kind === 'numeric' && spec.unit}
    <p class="aside" id="{uid}-aside">{t('lesson.answer.unit', { unit: spec.unit })}</p>
  {/if}
  <NearNote why={near ?? null} />
{/if}

<style>
  .choices {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .choices :global(.chip) {
    min-width: 52px;
    justify-content: center;
    font-size: var(--text-small);
  }

  .choices :global(.chip[aria-disabled='true']) {
    cursor: default;
  }

  /* After the right answer the other chips step back without losing contrast (I6). */
  .choices :global(.chip.settled) {
    border-color: var(--line-strong);
    color: var(--text-muted);
  }

  :global(.btn.options-open) {
    min-height: var(--control-h-lg);
    padding-block: var(--space-2);
    border-color: var(--line);
    white-space: normal;
    text-align: center;
  }

  :global(.btn.options-open .label) {
    overflow: visible;
    text-overflow: clip;
  }

  .aside {
    color: var(--text-muted);
    font-size: var(--text-small);
  }

  .sequence {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    padding: 0;
    list-style: none;
  }

  .seq-item {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 40px;
    padding: 0 var(--space-2) 0 var(--space-3);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-md);
    font-size: var(--text-small);
  }

  .seq-n {
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  .seq-text {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .field {
    display: flex;
    gap: var(--space-2);
    max-width: 320px;
  }

  .field.expr {
    max-width: 480px;
  }

  .field input {
    flex: 1;
    min-width: 0;
    min-height: var(--control-h);
    padding: 0 var(--space-3);
    border: var(--border) solid var(--control-border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text-strong);
    font-size: var(--text-body);
    font-variant-numeric: tabular-nums;
  }

  .field.expr input {
    font-family: var(--font-mono);
  }

  .field input::placeholder {
    color: var(--text-muted);
  }

  .field input[aria-invalid='true'] {
    border-color: var(--control-border-strong);
  }

  @media (pointer: coarse) {
    .field input {
      font-size: 16px;
    }
  }

  @media (hover: hover) {
    .field input:hover {
      border-color: var(--control-border-strong);
    }
  }

  /* The minus key is for touch keyboards without one (M18); a hardware keyboard has its own. */
  .field :global(.sign) {
    display: none;
    min-width: var(--hit);
    font-size: var(--text-h2);
  }

  @media (pointer: coarse) {
    .field :global(.sign) {
      display: inline-flex;
    }
  }
</style>

<script lang="ts">
  // One tutor reply in the conversation: while a model streams, its draft text marked as an
  // unverified draft; then the validated output (a question, a hint, or its fields), or a
  // failure line from the reason code. Model replies carry a meter line (tokens and cost; "local"
  // for Ollama, "cost unknown" where the provider reports no price). Every text from the tutor
  // or the learner is rendered as plain text. These are questions, hints and drafts, seen before
  // an answer: marks of linked meaning are never coloured here, only their words shown.
  import BrandMark from '../../lib/ui/BrandMark.svelte'
  import { hintLevelLabel, outputView, reasonLine } from '../../lib/data/tutor-text'
  import { t } from '../../lib/i18n'
  import { Icon, Tag } from '../../lib/ui'
  import { stripMarks } from '../../lib/ui/meaning'
  import type { TutorReply } from './tutor-reply'

  interface Props {
    id?: string
    reply: TutorReply
    /** The web demo (the local tutor runs in the browser). */
    web?: boolean
  }

  let { id, reply, web = false }: Props = $props()

  const view = $derived(reply.state === 'done' && reply.output ? outputView(reply.output) : null)
  const source = $derived(
    reply.source === 'model'
      ? reply.model
        ? t('tutor.source.model', { provider: reply.provider ?? '', model: reply.model })
        : (reply.provider ?? '')
      : web
        ? t('tutor.source.webLine')
        : t('tutor.source.localLine'),
  )
</script>

<div
  class="tutor"
  data-message-id={id}
  data-testid="tutor-message"
  data-source={reply.source}
  data-state={reply.state}
  data-code={reply.code ?? undefined}
  data-skill={reply.skill}
  aria-busy={reply.state === 'streaming'}
>
  <span class="who">
    <BrandMark />
    <span>{t('app.name')}</span>
  </span>

  {#if reply.state === 'streaming'}
    <p class="draft-line"><Tag tone="warning">{t('tutor.reply.draft')}</Tag><span>{t('tutor.reply.draftLine')}</span></p>
    <p class="text streaming" data-testid="tutor-streaming-text">{stripMarks(reply.text, { streaming: true }) || t('tutor.reply.waiting')}</p>
  {:else if view?.kind === 'question'}
    <p class="text" data-testid="tutor-output" data-type="tutor_turn">{stripMarks(view.text)}</p>
  {:else if view?.kind === 'hint'}
    <p class="text" data-testid="tutor-output" data-type="hint" data-level={view.level ?? undefined}>
      {#if view.level}<strong>{hintLevelLabel(view.level)}</strong>{' '}{/if}{stripMarks(view.text)}
    </p>
  {:else if view}
    <dl class="fields" data-testid="tutor-output" data-type={reply.output?.type}>
      {#each view.fields as f (f.key)}
        <div><dt>{f.key}</dt><dd>{stripMarks(f.text)}</dd></div>
      {/each}
    </dl>
  {:else}
    <p class="failure" data-testid="tutor-failure">
      <Icon name={reply.state === 'interrupted' ? 'circle-x' : 'circle-alert'} />
      <span>{reasonLine(reply.code)}</span>
    </p>
  {/if}

  <p class="footnote" data-testid="tutor-source">{source}</p>
  {#if reply.source === 'model' && reply.meter}
    <p class="footnote meter" data-testid="tutor-meter-line" data-cost={reply.meter.cost}>{reply.meter.text}</p>
  {/if}
</div>

<style>
  .tutor {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin-bottom: calc(-1 * var(--space-2));
  }

  .who {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-strong);
    font-size: var(--text-nav);
    font-weight: var(--weight-semibold);
  }

  .text {
    color: var(--text);
    font-size: var(--text-body);
    line-height: var(--leading-body);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .text strong {
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
  }

  /* Draft text is not the reply yet: quieter, with the tag above it. */
  .streaming {
    color: var(--text-muted);
  }

  .draft-line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .failure {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--text);
    font-size: var(--text-small);
  }

  .failure :global(.icon) {
    flex: none;
    width: var(--icon-sm);
    height: var(--icon-sm);
    color: var(--danger);
  }

  [data-state='interrupted'] .failure :global(.icon) {
    color: var(--text-muted);
  }

  .fields {
    display: grid;
    gap: var(--space-1);
    margin: 0;
    font-size: var(--text-small);
  }

  .fields dt {
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
  }

  .fields dd {
    margin: 0 0 var(--space-1);
    color: var(--text);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .footnote {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .meter {
    margin-top: calc(-1 * var(--space-1));
    font-variant-numeric: tabular-nums;
  }
</style>

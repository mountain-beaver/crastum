<script lang="ts">
  // Consent sheet (D-53, docs/tutor.md "Consent"), driven by the host's Preview: where the data
  // goes, through which provider and model, the data path in plain words, the limits, the kind
  // of request (a lesson draft shows its repair budget), the exact system and user texts and the
  // digest that Allow approves. Every way out without Allow (Cancel, Escape, the close button,
  // the scrim) declines: nothing is sent.
  import type { NetworkLabel, Preview } from '../../lib/bridge/tutor'
  import { t } from '../../lib/i18n'
  import { Button, Sheet } from '../../lib/ui'
  import { draftKindLine, kindName, practiceKindLine, sizeText } from '../../lib/data/tutor-text'

  interface Props {
    open: boolean
    preview: Preview | null
    network?: NetworkLabel | null
    /** Allow receives the scope: 'topic' only from "Allow for this topic" (D-79, conversation only). */
    onallow: (scope: 'once' | 'topic') => void
    ondecline: () => void
    /** Offer "Allow for this topic" beside "Allow once". */
    topic?: boolean
  }

  let { open = $bindable(), preview, network = null, onallow, ondecline, topic = false }: Props = $props()
  const uid = $props.id()

  let allowed: 'once' | 'topic' | null = null
  // A new preview starts undecided.
  $effect(() => {
    void preview
    allowed = null
  })

  function allow(scope: 'once' | 'topic' = 'once') {
    allowed = scope
    open = false
  }

  function decline() {
    allowed = null
    open = false
  }

  function onclose() {
    if (allowed) onallow(allowed)
    else ondecline()
    allowed = null
  }

  const seconds = (ms: number) => Math.round(ms / 100) / 10
  const kindLine = $derived.by(() => {
    const k = preview?.kind
    if (!k) return ''
    if (k.kind === 'pack_draft') return draftKindLine(k.max_repairs)
    if (k.kind === 'practice') return practiceKindLine(k.max_repairs)
    if (k.kind === 'rubric') return t('tutor.consent.kindRubric')
    if (k.kind === 'conversation') return t('tutor.consent.kindConversation', { skill: preview?.skill ?? '' })
    return t('tutor.consent.kindSkill', { skill: preview?.skill ?? '' })
  })
  const where = $derived(
    network?.kind === 'this_computer' ? t('tutor.consent.network.this_computer') : network?.kind === 'leaves_device' ? t('tutor.consent.network.leaves_device') : '',
  )
</script>

<Sheet bind:open title={t('tutor.consent.title')} description={t('tutor.consent.description')} {onclose} testid="consent-sheet">
  {#if preview}
    <dl class="consent">
      <dt>{t('tutor.consent.destination')}</dt>
      <dd data-testid="consent-destination" data-provider={preview.provider}>
        {t('tutor.consent.destinationValue', {
          destination: preview.destination,
          provider: kindName(preview.provider),
          model: preview.model || t('tutor.consent.defaultModel'),
        })}
        {#if where}<span class="where">{where}</span>{/if}
        <span class="endpoint">{preview.endpoint}</span>
      </dd>
      <dt>{t('tutor.consent.dataPath')}</dt>
      <dd data-testid="consent-data-path">{preview.data_path}</dd>
      <dt>{t('tutor.consent.limits')}</dt>
      <dd data-testid="consent-limits">
        {t('tutor.consent.limitsValue', {
          first: seconds(preview.limits.first_output_ms),
          total: seconds(preview.limits.total_ms),
          tokens: preview.limits.max_output_tokens,
          size: sizeText(preview.limits.max_output_bytes),
        })}
      </dd>
      <dt>{t('tutor.consent.kind')}</dt>
      <dd data-testid="consent-kind" data-kind={preview.kind.kind} data-repairs={'max_repairs' in preview.kind ? preview.kind.max_repairs : undefined}>
        {kindLine}
      </dd>
      <!-- The texts scroll inside 40vh: each is a labelled region the keyboard can reach (WCAG 2.1.1). -->
      <dt id="{uid}-system">{t('tutor.consent.system')}</dt>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <dd><pre class="text" role="region" tabindex="0" aria-labelledby="{uid}-system" data-testid="consent-system">{preview.system}</pre></dd>
      <dt id="{uid}-user">{t('tutor.consent.user')}</dt>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <dd><pre class="text" role="region" tabindex="0" aria-labelledby="{uid}-user" data-testid="consent-user">{preview.user}</pre></dd>
      <dt>{t('tutor.consent.digest')}</dt>
      <dd><code class="digest" data-testid="consent-digest">{preview.digest}</code></dd>
    </dl>
  {/if}
  {#snippet footer()}
    <Button data-initial-focus data-testid="consent-cancel" onclick={decline}>{t('action.cancel')}</Button>
    {#if topic}
      <Button data-testid="consent-allow-topic" disabled={!preview} onclick={() => allow('topic')}>{t('tutor.consent.allowTopic')}</Button>
    {/if}
    <Button variant="primary" data-testid="consent-allow" disabled={!preview} onclick={() => allow('once')}>{t('tutor.consent.allow')}</Button>
  {/snippet}
</Sheet>

<style>
  .consent {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    margin: 0;
  }

  dt {
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  dt:not(:first-child) {
    margin-top: var(--space-4);
  }

  dd {
    margin: 0;
    color: var(--text);
    font-size: var(--text-small);
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  .where,
  .endpoint {
    display: block;
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .endpoint {
    font-family: var(--font-mono);
  }

  .text {
    margin: var(--space-1) 0 0;
    max-height: 40vh;
    overflow: auto;
    padding: var(--space-3);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-md);
    background: var(--surface-sunken);
    color: var(--text);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
    line-height: 1.6;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .digest {
    font-family: var(--font-mono);
    font-size: var(--text-meta);
    overflow-wrap: anywhere;
  }
</style>

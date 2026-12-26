<script lang="ts">
  // Preview of a TXT or MD text (D4): shown before it is attached, and again when an imported
  // text is opened. The text is untrusted: it is rendered as plain text only, and long files
  // show their first part.
  import { formatKilobytes } from '../../lib/format'
  import { pdfLine } from '../../lib/data/tutor-text'
  import { t } from '../../lib/i18n'
  import { Button, Sheet } from '../../lib/ui'

  interface Props {
    open: boolean
    /** attach: preview of a chosen file · view: an imported text already in the library. */
    mode: 'attach' | 'view'
    name: string
    text: string
    /** "added 2h" for view mode. */
    added?: string
    onattach?: () => void
    onremove?: () => void
    onclose?: () => void
    /** The text came from a PDF (desktop): its pages, file size and whether it was cut. */
    pdf?: { pages: number; bytes: number; truncated: boolean } | null
  }

  let { open = $bindable(), mode, name, text, added, onattach, onremove, onclose, pdf = null }: Props = $props()

  const SHOWN = 4000
  const shown = $derived(text.slice(0, SHOWN))
  const lines = $derived(text.split('\n').length)
</script>

<Sheet
  bind:open
  {onclose}
  testid="import-preview"
  title={mode === 'attach' ? t('library.preview.attachTitle', { name }) : name}
  description={mode === 'attach' ? t('library.preview.attachLine') : t('library.preview.added', { when: added ?? '' }).replace(/\.\.$/, '.')}
>
  {#if pdf}
    <p class="stats" data-testid="preview-pdf">{pdfLine(pdf.pages, formatKilobytes(pdf.bytes))}</p>
    {#if pdf.truncated}<p class="stats" data-testid="preview-pdf-truncated">{t('library.preview.pdfTruncated')}</p>{/if}
  {/if}
  <p class="stats" data-testid="preview-stats">{t('library.preview.stats', { characters: text.length, lines })}</p>
  <pre class="text" data-testid="preview-text">{shown}</pre>
  {#if text.length > SHOWN}
    <p class="stats">{t('library.preview.truncated', { shown: SHOWN })}</p>
  {/if}
  {#snippet footer()}
    {#if mode === 'attach'}
      <Button data-initial-focus onclick={() => (open = false)}>{t('action.cancel')}</Button>
      <Button variant="primary" data-testid="import-attach" onclick={onattach}>{t('library.preview.attach')}</Button>
    {:else}
      <Button data-initial-focus onclick={() => (open = false)}>{t('action.close')}</Button>
      <Button icon="trash-2" onclick={onremove}>{t('library.preview.remove')}</Button>
    {/if}
  {/snippet}
</Sheet>

<style>
  .stats {
    margin-bottom: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .text {
    margin: 0 0 var(--space-2);
    padding: var(--space-3);
    border-radius: var(--radius-md);
    background: var(--surface-sunken);
    font-family: var(--font-mono);
    font-size: var(--text-meta);
    line-height: 1.55;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
</style>

<script lang="ts">
  // Library (D4): built-in lessons (Sources), imported text with a preview before attach
  // (Imported) and notes by topic (Notes). Import is available on every tab: TXT and MD files
  // everywhere, PDF text in the desktop app (`pdf_import`: the host opens its own dialog and
  // extracts the text; the same preview comes before attach, D-64).
  import { content } from '../../lib/bridge/content'
  import { relativeTime } from '../../lib/format'
  import { t } from '../../lib/i18n'
  import { router } from '../../lib/router/router.svelte'
  import { Button, Empty, Icon, Page, Row, Tabs } from '../../lib/ui'
  import type { ImportedText } from '../settings/backup'
  import { library, readCandidate, shortName, type Candidate, type ImportFailure } from './library.svelte'
  import { reasonOf } from '../../lib/bridge/tutor'
  import { data } from '../../lib/data/app.svelte'
  import { tutor } from '../../lib/data/tutor.svelte'
  import { reasonLine } from '../../lib/data/tutor-text'
  import { IMPORTED_TEXT_MAX } from '../settings/backup'
  import PreviewSheet from './PreviewSheet.svelte'

  const tabs = $derived([
    { id: 'sources', label: t('library.tab.sources') },
    { id: 'notes', label: t('library.tab.notes') },
    { id: 'imported', label: t('library.tab.imported') },
  ])

  let fileInput: HTMLInputElement | undefined = $state()
  let importButton: HTMLButtonElement | undefined = $state()
  /** Announced in the status region; `error` styles it as a problem. */
  let message = $state({ text: '', error: false })
  let sheetOpen = $state(false)
  let sheetMode = $state<'attach' | 'view'>('attach')
  let candidate = $state<Candidate>({ name: '', text: '' })
  /** What the PDF import found (pages, size, whether the text was cut), for the preview. */
  let pdf = $state<{ pages: number; bytes: number; truncated: boolean } | null>(null)
  let pdfBusy = $state(false)

  async function importPdf() {
    const port = tutor.port
    if (!port || pdfBusy) return
    pdfBusy = true
    message = { text: '', error: false }
    try {
      const got = await port.pdfImport()
      if (!got) return
      // Plain text only; a text longer than the library keeps holds its first part.
      const cut = got.text.length > IMPORTED_TEXT_MAX
      const read: Candidate = { name: shortName(got.file_name), text: cut ? got.text.slice(0, IMPORTED_TEXT_MAX) : got.text }
      const problem = library.check(read)
      if (problem) return fail(problem, read.name)
      candidate = read
      pdf = { pages: got.pages, bytes: got.bytes, truncated: got.truncated || cut }
      sheetMode = 'attach'
      sheetOpen = true
    } catch (e) {
      message = { text: reasonLine(reasonOf(e)), error: true }
    } finally {
      pdfBusy = false
    }
  }
  let viewing = $state<ImportedText>({ id: '', name: '', text: '', added: 0 })

  const when = (ms: number) => relativeTime(new Date(ms), new Date())
  const threadOf = (topic: string) => content.threads().find((th) => th.topic === topic)

  function fail(reason: ImportFailure, name: string) {
    message = { text: t(`library.error.${reason}`, { name }), error: true }
  }

  async function onfile(e: Event) {
    const input = e.currentTarget as HTMLInputElement
    const file = input.files?.[0]
    input.value = ''
    if (!file) return
    message = { text: '', error: false }
    const read = await readCandidate(file)
    if (typeof read === 'string') return fail(read, file.name)
    const problem = library.check(read)
    if (problem) return fail(problem, file.name)
    candidate = read
    pdf = null
    sheetMode = 'attach'
    sheetOpen = true
  }

  function attach() {
    const { entry, saved } = library.attach(candidate)
    message = saved
      ? { text: t('library.status.attached', { name: entry.name }), error: false }
      : { text: t('library.status.attachedUnsaved', { name: entry.name }), error: true }
    sheetOpen = false
    router.setTab('imported')
  }

  function view(entry: ImportedText) {
    viewing = entry
    sheetMode = 'view'
    sheetOpen = true
  }

  function remove() {
    const entry = viewing
    library.remove(entry.id)
    message = { text: t('library.status.removed', { name: entry.name }), error: false }
    sheetOpen = false
  }

  const chooseFile = () => fileInput?.click()

  /** The sheet returns focus to its opener; when the opener is gone (the row was removed, the
   *  empty state was replaced by the list) focus goes to the Import button instead (E8). */
  function afterSheet() {
    const a = document.activeElement
    // A browser may still report the button of the just-closed sheet as active until its next frame.
    if (!a || a === document.body || !a.isConnected || a.closest('dialog:not([open])')) importButton?.focus()
  }
</script>

<Page title={t('library.title')} subtitle={t('library.subtitle')}>
  {#snippet actions()}
    {#if data.host === 'native'}
      <Button icon="file-text" disabled={pdfBusy || !tutor.port} data-testid="library-import-pdf" onclick={() => void importPdf()}>{t('library.importPdf')}</Button>
    {/if}
    <Button icon="upload" bind:element={importButton} onclick={chooseFile}>{t('library.import')}</Button>
  {/snippet}

  <input
    bind:this={fileInput}
    class="file"
    type="file"
    accept=".md,.txt,text/plain,text/markdown"
    aria-label={t('library.import.fileLabel')}
    tabindex="-1"
    data-testid="library-file"
    onchange={onfile}
  />
  <Tabs {tabs} selected={router.tab ?? 'sources'} label={t('library.tabs')} idPrefix="library" onselect={(id) => router.setTab(id)}>
    <div class="status" role="status" aria-atomic="true" data-testid="library-status">
      {#if message.text}
        <p class="notice" class:error={message.error}>
          <Icon name={message.error ? 'circle-alert' : 'circle-check'} />
          <span>{message.text}</span>
        </p>
      {/if}
    </div>
    {#if router.tab === 'notes'}
      {#if library.notes.length === 0}
        <Empty
          title={t('library.notes.empty.title')}
          line={t('library.notes.empty.line')}
          action={{ label: t('library.notes.empty.action'), onclick: () => router.go('lesson') }}
        />
      {:else}
        <div data-testid="notes-list">
          {#each library.notes as note (note.id)}
            {@const thread = note.threadId ? content.thread(note.threadId) : note.topic ? threadOf(note.topic) : undefined}
            {#if thread}
              <Row
                icon="notebook-pen"
                title={content.threadTitle(thread)}
                fact={note.text}
                onclick={() => router.openThread(thread.id)}
              />
            {/if}
          {/each}
        </div>
      {/if}
    {:else if router.tab === 'imported'}
      {#if library.imported.length === 0}
        <Empty
          title={t('library.imported.empty.title')}
          line={t('library.imported.empty.line')}
          action={{ label: t('library.imported.empty.action'), onclick: chooseFile }}
        />
      {:else}
        <div data-testid="imported-list">
          {#each library.imported as entry (entry.id)}
            <Row
              icon="file-text"
              title={entry.name}
              fact={t('library.imported.fact', { characters: entry.text.length, when: when(entry.added) })}
              onclick={() => view(entry)}
            />
          {/each}
        </div>
      {/if}
      <p class="note">{t('library.imported.privacy')}</p>
    {:else}
      {#each content.subjects() as subject (subject.id)}
        <section class="group" aria-labelledby="library-{subject.id}">
          <h2 id="library-{subject.id}">{subject.name}</h2>
          {#each content.topics().filter((tp) => tp.subject === subject.id) as topic (topic.id)}
            {@const thread = threadOf(topic.id)}
            <Row
              icon="book-open"
              title={topic.title}
              fact={topic.sceneTitle}
              onclick={thread ? () => router.openThread(thread.id) : undefined}
            />
          {/each}
        </section>
      {/each}
    {/if}
  </Tabs>
  {#if data.host === 'web'}
    <p class="note" data-testid="library-pdf-note">{t('library.pdfWeb')}</p>
  {/if}
</Page>

<PreviewSheet
  bind:open={sheetOpen}
  mode={sheetMode}
  name={sheetMode === 'attach' ? candidate.name : viewing.name}
  text={sheetMode === 'attach' ? candidate.text : viewing.text}
  added={when(viewing.added)}
  pdf={sheetMode === 'attach' ? pdf : null}
  onattach={attach}
  onremove={remove}
  onclose={afterSheet}
/>

<style>
  .file {
    display: none;
  }

  .status:has(.notice) {
    margin-bottom: var(--space-4);
  }

  .notice {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-3);
    border: var(--border) solid var(--line-strong);
    border-radius: var(--radius-md);
    font-size: var(--text-small);
  }

  .notice :global(.icon) {
    flex: none;
    color: var(--success);
  }

  .notice.error :global(.icon) {
    color: var(--danger);
  }

  .group {
    margin-bottom: var(--space-6);
  }

  h2 {
    padding: 0 var(--space-2);
    margin-bottom: var(--space-1);
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .note {
    margin-top: var(--space-4);
    padding: 0 var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-meta);
  }
</style>

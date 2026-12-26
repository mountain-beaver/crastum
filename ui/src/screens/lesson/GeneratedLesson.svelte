<script lang="ts">
  // A lesson a model drafted (docs/generation.md): marked Generated until a placement check over
  // this exact pack passes every goal. Tasks run as core sessions on the generated pack (the
  // content port, as for built-in lessons); the placement check is a core run of kind
  // `placement`, answered with the same answer controls, then `generated_clear`. The core grades
  // everything; this view only collects answers and shows the core's verdicts.
  //
  // One instance per thread, pack and revision (the lesson screen keys it). The open task's
  // session is the thread's session, so tutor requests carry the task and its mode (Solo turns
  // the tutor off); a change of mode opens the unsolved task again in the new mode. Everything a
  // task shows comes before its answer, so marks of linked meaning are never coloured here; the
  // core gives no explanation in this view (it is shown in Review).
  import BrandMark from '../../lib/ui/BrandMark.svelte'
  import { onDestroy, onMount, tick, untrack } from 'svelte'
  import type { GeneratedItem } from '../../lib/bridge/tutor'
  import { reasonOf } from '../../lib/bridge/tutor'
  import type { AssessmentResult, Mode, NotAskedDetail, RunStatus, SessionOpened } from '../../lib/bridge/wire'
  import { buildAnswer, emptyDraft, type AnswerDraft } from '../../lib/data/answer'
  import { data } from '../../lib/data/app.svelte'
  import { errorMessage, expressionMessage, notAsked } from '../../lib/data/errors'
  import { generatedRunId, generatedSessionId } from '../../lib/data/ids'
  import { SubmitGate } from '../../lib/data/submit'
  import { tutor } from '../../lib/data/tutor.svelte'
  import { reasonLine } from '../../lib/data/tutor-text'
  import { t } from '../../lib/i18n'
  import { Button, Evidence, Icon, Tag } from '../../lib/ui'
  import { stripMarks } from '../../lib/ui/meaning'
  import { emptyEvidence, evidenceOf, submissionKey } from '../../lib/data/evidence'
  import AnswerInput from './AnswerInput.svelte'
  import { splitGap } from './typed'
  import type { LessonThread } from './state.svelte'

  interface Props {
    thread: LessonThread
    item: GeneratedItem
  }

  let { thread, item }: Props = $props()
  const uid = $props.id()

  const pack = $derived(item.summary)
  const tasks = $derived(pack.tasks)
  const mode: Mode = $derived(thread.solo ? 'solo' : 'guided')

  // ---------------------------------------------------------------- tasks

  let index = $state(0)
  let session = $state.raw<SessionOpened | null>(null)
  let draft: AnswerDraft = $state(emptyDraft({ kind: 'integer' }))
  /** Reasoning and confidence for the next answer (D-62). */
  let evidence = $state(emptyEvidence())
  let runEvidence = $state(emptyEvidence())
  let verdict: boolean | null = $state(null)
  let solvedHere = $state(new Set<string>())
  let error: string | null = $state(null)
  /** The task could not be opened: Retry opens it again. */
  let loadFailed = $state(false)
  let busy = $state(false)
  const gate = new SubmitGate()
  /** Bumped by every begin (and on destroy): a reply for an older one is dropped. */
  let seq = 0
  let opening: Promise<void> | null = null

  let promptEl: HTMLElement | undefined = $state()
  let nextEl: HTMLButtonElement | undefined = $state()
  let retryEl: HTMLButtonElement | undefined = $state()
  let startEl: HTMLButtonElement | undefined = $state()
  let placementPrompt: HTMLElement | undefined = $state()
  let field: HTMLInputElement | undefined = $state()
  /** The last typed answer was close and not taken as an attempt. */
  let near: NotAskedDetail['why'] | null = $state(null)
  let resultEl: HTMLElement | undefined = $state()

  /** The thread's task in progress is this view's open session (or none while it opens). */
  function publish(s: SessionOpened | null) {
    thread.session = s
  }

  /** Opens task `i` in the current mode; `focus` moves focus to its prompt (or Retry) after. */
  async function begin(i: number, focus = false) {
    const task = tasks[i]
    if (!task) return
    const my = ++seq
    const m = mode
    index = i
    // Nothing of the previous task stays under the new one while it opens.
    session = null
    publish(null)
    draft = emptyDraft({ kind: 'integer' })
    verdict = null
    error = null
    near = null
    loadFailed = false
    busy = true
    gate.reset()
    const run = (async () => {
      try {
        const s = await data.attempt((p) =>
          p.sessionBegin({
            thread_id: thread.id,
            session_id: generatedSessionId(item.pack_id, item.rev, task.id, m),
            pack_id: item.pack_id,
            pack_rev: item.rev,
            task_id: task.id,
            mode: m,
          }),
        )
        if (my !== seq) return
        session = s
        draft = emptyDraft(s.view.input)
        gate.reset()
        if (s.view.solved) solvedHere = new Set([...solvedHere, task.id])
        publish(s)
      } catch (e) {
        if (my !== seq) return
        error = errorMessage(e).body
        loadFailed = true
      } finally {
        if (my === seq) busy = false
        if (thread.opening === opening) thread.opening = null
      }
    })()
    opening = run
    thread.opening = run
    await run
    if (my !== seq) return
    // The mode changed while it opened: the unsolved task opens again in the new mode.
    const opened = session as SessionOpened | null
    if (opened && m !== mode && !solvedHere.has(task.id)) return begin(i, focus)
    if (focus) {
      await tick()
      ;(loadFailed ? retryEl : (promptEl ?? field))?.focus({ preventScroll: true })
    }
  }

  onMount(() => {
    void begin(0)
  })

  onDestroy(() => {
    seq += 1
    if (session && thread.session === session) thread.session = null
    if (opening && thread.opening === opening) thread.opening = null
  })

  // Guided or Solo chosen in the composer: an unsolved task continues in a session of that mode.
  $effect(() => {
    const m = mode
    untrack(() => {
      const s = session
      if (s && s.view.mode !== m && !solvedHere.has(s.view.task)) void begin(index)
    })
  })

  const current = $derived(tasks[index])
  /** The open session belongs to the task shown (never an earlier one while the next opens). */
  const ready = $derived(!!session && !!current && session.view.task === current.id)
  const solved = $derived(!!current && solvedHere.has(current.id))
  const allSolved = $derived(tasks.length > 0 && tasks.every((x) => solvedHere.has(x.id)))
  const hasNext = $derived(index + 1 < tasks.length)
  /** A typed answer with a gap is written inside the prompt. */
  const gapped = $derived(ready && session?.view.input.kind === 'text' && !!splitGap(session.view.prompt))

  async function check(e?: SubmitEvent) {
    e?.preventDefault()
    const s = session
    const task = tasks[index]
    if (!s || !task || s.view.task !== task.id || busy) return
    const built = buildAnswer(s.view.input, draft, null)
    if (!built.ok) {
      error = t(built.error)
      return
    }
    // The same unchanged answer was graded already: say so instead of sending nothing silently.
    if (gate.graded(submissionKey(built.answer, undefined))) {
      error = t('lesson.task.unchanged')
      return
    }
    const my = seq
    error = null
    near = null
    busy = true
    let solvedNow = false
    try {
      const ev = evidenceOf(evidence)
      const out = await gate.run(submissionKey(built.answer, ev), (event) =>
        data.attempt((p) => p.attemptSubmit({ session_id: s.view.session_id, client_event: event, answer: built.answer, evidence: ev })),
        submissionKey(built.answer, undefined),
      )
      if (!out || my !== seq) return
      evidence = emptyEvidence()
      verdict = out.receipt.correct === true
      if (out.receipt.solved) {
        solvedHere = new Set([...solvedHere, s.view.task])
        solvedNow = true
      }
    } catch (err) {
      if (my !== seq) return
      near = notAsked(err)
      if (near) verdict = null
      else error = expressionMessage(err) ?? errorMessage(err).body
    } finally {
      if (my === seq) busy = false
    }
    // Check is gone once the task is solved: focus goes to what comes next (E8).
    if (solvedNow && my === seq) {
      await tick()
      ;(nextEl ?? startEl ?? promptEl)?.focus({ preventScroll: true })
    }
  }

  // ---------------------------------------------------------------- placement check

  let run: RunStatus | null = $state.raw(null)
  let runDraft: AnswerDraft = $state(emptyDraft({ kind: 'integer' }))
  let runError: string | null = $state(null)
  let runBusy = $state(false)
  let runNear: NotAskedDetail['why'] | null = $state(null)
  let outcome: { cleared: boolean; result: AssessmentResult; line: string } | null = $state(null)

  /** After a placement step: the new question's prompt, else the result (E8). */
  async function focusPlacement() {
    await tick()
    ;(run?.current ? placementPrompt : (resultEl ?? startEl))?.focus({ preventScroll: true })
  }

  async function startPlacement() {
    if (runBusy) return
    runBusy = true
    runError = null
    outcome = null
    try {
      run = await data.attempt((p) =>
        p.runStart({ run_id: generatedRunId(item.pack_id, item.rev), thread_id: thread.id, kind: 'placement', pack_id: item.pack_id, pack_rev: item.rev }),
      )
      runDraft = run.current ? emptyDraft(run.current.input) : runDraft
      if (!run.current) await finishPlacement(run)
    } catch (e) {
      runError = errorMessage(e).body
    } finally {
      runBusy = false
    }
    await focusPlacement()
  }

  async function answerPlacement(e?: SubmitEvent) {
    e?.preventDefault()
    const r = run
    const itemView = r?.current
    if (!r || !itemView || runBusy) return
    const built = buildAnswer(itemView.input, runDraft, null)
    if (!built.ok) {
      runError = t(built.error)
      return
    }
    runBusy = true
    runError = null
    runNear = null
    const before = r.cursor
    let moved = false
    try {
      let next: RunStatus
      try {
        next = await data.attempt((p) => p.runAnswer({ run_id: r.run_id, answer: built.answer, evidence: evidenceOf(runEvidence) }))
      } catch (err) {
        // The answer may have been recorded before the reply was lost: never send it twice.
        const now = await data.call((p) => p.runStatus({ run_id: r.run_id }), { quiet: true })
        if (!now || now.cursor <= before) throw err
        next = now
      }
      run = next
      runEvidence = emptyEvidence()
      moved = true
      if (next.current) runDraft = emptyDraft(next.current.input)
      else await finishPlacement(next)
    } catch (err) {
      runNear = notAsked(err)
      if (!runNear) runError = expressionMessage(err) ?? errorMessage(err).body
    } finally {
      runBusy = false
    }
    if (moved) await focusPlacement()
  }

  function goalName(id: string): string {
    return stripMarks(tasks.find((x) => x.id === id)?.title ?? id)
  }

  async function finishPlacement(r: RunStatus) {
    const result = await data.attempt((p) => p.runFinish({ run_id: r.run_id }))
    const port = tutor.port
    run = null
    if (!port) {
      outcome = { cleared: false, result, line: reasonLine('needs_model') }
      return
    }
    try {
      const cleared = await port.generatedClear({ pack_id: item.pack_id, run_id: r.run_id })
      tutor.putGenerated(cleared)
      outcome = { cleared: !cleared.generated, result, line: '' }
    } catch (e) {
      const code = reasonOf(e)
      const d = (e as { detail?: { id?: unknown } }).detail
      const goal = d && typeof d.id === 'string' ? d.id : null
      const line = code === 'goal_not_passed' && goal ? t('tutor.generated.notClearedGoal', { goal: goalName(goal) }) : reasonLine(code)
      outcome = { cleared: false, result, line }
    }
  }
</script>

{#snippet control()}
  {#if ready && session}
    <AnswerInput
      spec={session.view.input}
      {draft}
      disabled={busy || solved}
      invalid={!!error}
      labelledby="{uid}-q"
      describedby="{uid}-status"
      prompt={session.view.prompt}
      promptId="{uid}-q"
      {near}
      bind:field
      onsubmit={() => void check()}
      oninput={() => {
        error = null
        near = null
      }}
    />
  {/if}
{/snippet}

<div class="tutor" data-testid="tutor-intro">
  <span class="who">
    <BrandMark />
    <span>{t('app.name')}</span>
    {#if item.generated}<span data-testid="generated-tag"><Tag tone="warning">{t('tutor.generated.tag')}</Tag></span>{/if}
  </span>
  <p class="text">{t('tutor.generated.intro')}</p>
  {#if pack.goals.length}
    <p class="cap" id="{uid}-goals">{t('tutor.generated.goals')}</p>
    <ul class="goals" aria-labelledby="{uid}-goals">
      {#each pack.goals as g (g)}<li>{goalName(g)}</li>{/each}
    </ul>
  {/if}
</div>

{#if run?.current}
  {@const q = run.current}
  <form class="card" data-testid="placement" onsubmit={answerPlacement} novalidate>
    <p class="eyebrow">{t('tutor.generated.placementOf', { n: run.cursor + 1, total: run.total })}</p>
    <h2 id="{uid}-pq" tabindex="-1" bind:this={placementPrompt}>{stripMarks(q.prompt)}</h2>
    <AnswerInput spec={q.input} draft={runDraft} disabled={runBusy} invalid={!!runError} labelledby="{uid}-pq" near={runNear} onsubmit={() => void answerPlacement()} oninput={() => ((runError = null), (runNear = null))} />
    {#if runError}<p class="error" role="alert">{runError}</p>{/if}
    <Evidence bind:draft={runEvidence} disabled={runBusy} />
    <div class="foot">
      <Button type="submit" variant="primary" disabled={runBusy} data-testid="placement-next">
        {run.cursor + 1 === run.total ? t('tutor.generated.finish') : t('tutor.generated.next')}
      </Button>
    </div>
  </form>
{:else}
  {#if current}
    <form
      class="card"
      data-testid="generated-task"
      data-task={current.id}
      data-mode={ready ? session?.view.mode : undefined}
      aria-busy={busy}
      onsubmit={check}
      novalidate
    >
      <p class="eyebrow">{t('tutor.generated.task', { n: index + 1, total: tasks.length })}</p>
      {#if gapped}
        {@render control()}
      {:else}
        <h2 id="{uid}-q" tabindex="-1" bind:this={promptEl}>{stripMarks((ready ? session?.view.prompt : current.prompt) ?? '')}</h2>
        {@render control()}
      {/if}
      <!-- One mounted live region announces each verdict (E8). -->
      <div class="status" id="{uid}-status" role="status" data-testid="generated-status">
        {#if verdict !== null}
          <p class="line" class:ok={verdict} data-testid="generated-feedback" data-correct={verdict}>
            <Icon name={verdict ? 'check' : 'x'} />{verdict ? t('tutor.generated.correct') : t('tutor.generated.wrong')}
          </p>
        {/if}
        {#if allSolved}<p class="note">{t('tutor.generated.solved')}</p>{/if}
      </div>
      {#if error}<p class="error" role="alert" data-testid="generated-error">{error}</p>{/if}
      {#if ready && !solved}
        <Evidence bind:draft={evidence} disabled={busy} />
      {/if}
      <div class="foot">
        {#if solved && hasNext}
          <Button variant="primary" iconEnd="arrow-right" bind:element={nextEl} data-testid="generated-next" onclick={() => void begin(index + 1, true)}>
            {t('tutor.generated.nextTask')}
          </Button>
        {:else if loadFailed && !session}
          <Button variant="primary" bind:element={retryEl} disabled={busy} data-testid="generated-retry" onclick={() => void begin(index, true)}>
            {t('lesson.task.reload')}
          </Button>
        {:else if !solved}
          <Button type="submit" variant="primary" disabled={busy || !ready} data-testid="generated-check">{t('tutor.generated.check')}</Button>
        {/if}
      </div>
    </form>
  {/if}

  <div class="placement">
    <div class="status" role="status">
      {#if outcome}
        <p class="result" data-testid="placement-result" data-cleared={outcome.cleared} tabindex="-1" bind:this={resultEl}>
          <Icon name={outcome.cleared ? 'circle-check' : 'circle-alert'} />
          <span>
            {outcome.cleared
              ? t('tutor.generated.cleared', { score: outcome.result.score, total: outcome.result.total })
              : t('tutor.generated.notCleared', { score: outcome.result.score, total: outcome.result.total, reason: outcome.line })}
          </span>
        </p>
      {/if}
    </div>
    {#if item.generated}
      <Button icon="clipboard-check" disabled={runBusy} bind:element={startEl} data-testid="placement-start" onclick={() => void startPlacement()}>
        {outcome ? t('tutor.generated.again') : t('tutor.generated.placement')}
      </Button>
    {/if}
    {#if runError && !run}<p class="error" role="alert">{runError}</p>{/if}
  </div>
{/if}

<style>
  .tutor {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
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
  }

  .cap,
  .eyebrow {
    color: var(--text-muted);
    font-size: var(--text-meta);
    font-weight: var(--weight-medium);
  }

  .goals {
    display: grid;
    gap: var(--space-1);
    padding-left: var(--space-5);
    list-style: disc;
    font-size: var(--text-small);
    overflow-wrap: anywhere;
  }

  .card {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-4);
    border: var(--border) solid var(--line);
    border-radius: var(--radius-lg);
    background: var(--surface);
  }

  h2 {
    color: var(--text-strong);
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-body);
    overflow-wrap: anywhere;
  }

  .foot {
    display: flex;
    justify-content: flex-end;
  }

  .line,
  .result {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-small);
    color: var(--danger);
  }

  .line.ok {
    color: var(--success);
  }

  .result {
    color: var(--text);
  }

  .line :global(.icon),
  .result :global(.icon) {
    flex: none;
    width: var(--icon-sm);
    height: var(--icon-sm);
  }

  .result :global(.icon) {
    color: var(--accent);
  }

  .error {
    color: var(--danger);
    font-size: var(--text-small);
  }

  .status {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  /* The live region stays mounted; empty, it takes no room in the card's gap. */
  .status:empty {
    margin-top: calc(-1 * var(--space-3));
  }

  .note {
    color: var(--text-muted);
    font-size: var(--text-meta);
  }

  .placement {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-3);
  }
</style>

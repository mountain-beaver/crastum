// Native adapter of the content port: one typed Tauri command per method
// (desktop/src/commands.rs, docs/storage.md). The host validates every request again,
// grades through atlas-core and persists in SQLite; this file only names commands and
// normalizes errors. `invoke` is injected so the adapter is testable without Tauri.
import type * as W from './wire'
import { PortError, hasEvidence, toPortError, type ContentPort } from './port'

export type Invoke = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>

/** A call the desktop host cannot serve yet. */
const unavailable = () =>
  Promise.reject(new PortError({ code: 'unavailable', message: 'the desktop host does not offer the solution yet', retryable: false }))

/** The host leaves out `pinned` and `chat_mode` while they are at their defaults. */
const summary = (t: W.ThreadSummary): W.ThreadSummary => ({ ...t, pinned: t.pinned ?? false, chat_mode: t.chat_mode ?? 'explain' })

export function createNativePort(invoke: Invoke): ContentPort {
  async function call<T>(cmd: string, request?: object): Promise<T> {
    try {
      return await invoke<T>(cmd, request === undefined ? undefined : { request })
    } catch (e) {
      throw toPortError(e)
    }
  }

  const threadCall = async (cmd: string, r: object) => summary(await call<W.ThreadSummary>(cmd, r))

  return {
    host: 'native',
    packList: () => call('pack_list'),
    storeStatus: () => call('store_status'),
    threadList: async (r = {}) => (await call<W.ThreadSummary[]>('thread_list', r)).map(summary),
    threadCreate: (r) => threadCall('thread_create', r),
    threadOpen: async (r) => {
      const d = await call<W.ThreadDetail>('thread_open', r)
      return { ...d, thread: summary(d.thread) }
    },
    threadRename: (r) => threadCall('thread_rename', r),
    threadArchive: (r) => threadCall('thread_archive', r),
    threadDelete: async (r) => {
      await call('thread_delete', r)
    },
    threadPin: (r) => threadCall('thread_pin', r),
    threadSetMode: (r) => threadCall('thread_set_mode', r),
    threadStateSave: (r) => call('thread_state_save', r),
    messageAppend: (r) => call('message_append', r),
    noteList: () => call('note_list'),
    noteSave: (r) => call('note_save', r),
    noteDelete: (r) => call('note_delete', r),
    preferencesGet: () => call('preferences_get'),
    preferencesUpdate: (r) => call('preferences_update', r),
    sessionBegin: (r) => call('session_begin', r),
    sessionOpen: (r) => call('session_open', r),
    draftSave: (r) => call('draft_save', r),
    hintRequest: (r) => call('hint_request', r),
    // The desktop host has no solution commands yet (WP-03 added them to the core and the web
    // bindings only): the solution is reported as unavailable instead of invoking a missing command.
    solutionOffer: unavailable,
    solutionDecline: unavailable,
    solutionConfirm: unavailable,
    // With reasoning or confidence the stage 04 command stores them apart (D-62); the
    // answer is graded the same either way.
    attemptSubmit: ({ evidence, ...r }) =>
      hasEvidence(evidence) ? call('attempt_submit_with_evidence', { ...r, evidence }) : call('attempt_submit', r),
    runStart: (r) => call('run_start', r),
    runStatus: (r) => call('run_status', r),
    runsOpen: () => call('runs_open'),
    runPendingSave: (r) => call('run_pending_save', r),
    runAnswer: ({ evidence, ...r }) =>
      hasEvidence(evidence) ? call('run_answer_with_evidence', { ...r, evidence }) : call('run_answer', r),
    runFinish: (r) => call('run_finish', r),
    planGet: () => call('plan_get'),
    planPropose: (r) => call('plan_propose', r),
    planProposePlacement: (r) => call('plan_propose_placement', r),
    planApply: (r) => call('plan_apply', r),
    planUndo: () => call('plan_undo'),
    backupExport: () => call('backup_export'),
    threadExportMarkdown: (r) => call('thread_export_markdown', r),
    // The host opens its own dialog: the page never passes a file or a path.
    backupPreview: () => call('backup_preview'),
    backupRestore: (r) => call('backup_restore', r),
    backupDiscard: () => call('backup_discard'),
    reviewQueue: (r = {}) => call('review_queue', r),
    reviewAnswer: ({ evidence, ...r }) => call('review_answer', hasEvidence(evidence) ? { ...r, evidence } : r),
    calibration: () => call('calibration'),
    knowledgeMap: (r) => call('knowledge_map', r),
    planGraph: (r) => call('plan_graph', r),
    mixedCheckStart: (r) => call('mixed_check_start', r),
    labPack: () => call('lab_pack'),
    labReading: (r) => call('lab_reading', r),
  }
}

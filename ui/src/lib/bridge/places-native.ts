// Native adapter of the places port (D-118): one host command per method, `{request}` as the
// other adapters send it. The host validates, stores and computes through atlas-core.
import { localDayStart } from '../format'
import { toPortError } from './port'
import type { Invoke } from './native'
import type { PlacesPort } from './places'

/** A places port, and whether it computes (firmness, goal states, scoped review). */
export type PlacesAdapter = PlacesPort & { readonly computed: boolean }

export function createNativePlaces(invoke: Invoke): PlacesAdapter {
  async function call<T>(cmd: string, request?: object): Promise<T> {
    try {
      return await invoke<T>(cmd, request === undefined ? undefined : { request })
    } catch (e) {
      throw toPortError(e)
    }
  }
  // The host computes step states from the learner's day, as for the lists.
  const today = () => ({ day_start_utc: localDayStart(new Date()) })
  const done = async (cmd: string, request: object) => {
    await call(cmd, request)
  }

  return {
    computed: true,
    folderList: () => call('folder_list'),
    folderSave: (r) => call('folder_save', r),
    folderDelete: (r) => done('folder_delete', r),
    threadPlace: (r) => done('thread_place', r),
    skillList: (r) => call('skill_list', r),
    taskWithdraw: (r) => done('task_withdraw', r),
    taskRestore: (r) => done('task_restore', r),
    withdrawnList: () => call('withdrawn_list'),
    threadAsideGet: (r) => call('thread_aside_get', r),
    threadAsidePut: (r) => done('thread_aside_put', r),
    goalList: (r) => call('goal_list', r),
    goalDraft: (r) => call('goal_draft', r),
    goalDraftCancel: (r) => done('goal_draft_cancel', r),
    goalSave: (r) => call('goal_save', { ...r, ...today() }),
    goalStep: (r) => call('goal_step', { ...r, ...today() }),
    goalDelete: (r) => done('goal_delete', r),
    topicLabel: (r) => call('topic_label', r),
  }
}

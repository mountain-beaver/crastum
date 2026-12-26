// Native adapter of the tutor port: one host command per method (desktop/src, stage 05).
// `invoke(name, { request })`, or `invoke(name)` for the commands without a request; the
// streaming commands also pass `onEvent`, a Tauri Channel. Both `invoke` and the channel
// factory are injected, so the adapter is testable without Tauri.
import { toPortError } from './port'
import type { ChatEvent } from './chat'
import type { Invoke } from './native'
import { reasonOf, type DraftEvent, type TutorEvent, type TutorPort } from './tutor'

/** Makes a Tauri `Channel` delivering each message to `onmessage` (`new Channel(onmessage)`). */
export type ChannelFactory = <T>(onmessage: (message: T) => void) => unknown

export function createNativeTutor(invoke: Invoke, channel: ChannelFactory): TutorPort {
  async function call<T>(cmd: string, request?: object, onEvent?: unknown): Promise<T> {
    const args: Record<string, unknown> | undefined =
      request === undefined ? undefined : onEvent === undefined ? { request } : { request, onEvent }
    try {
      return await invoke<T>(cmd, args)
    } catch (e) {
      throw toPortError(e)
    }
  }

  return {
    host: 'native',
    configGet: () => call('tutor_config_get'),
    // An address the app does not know is confirmed in a dialog of the host, then saved.
    providerSave: async (r) => {
      try {
        return await call('tutor_provider_save', r)
      } catch (e) {
        if (reasonOf(e) !== 'address_not_confirmed') throw e
        if (!(await call<boolean>('tutor_address_confirm', { endpoint: r.endpoint }))) throw e
        return call('tutor_provider_save', r)
      }
    },
    providerRemove: (r) => call('tutor_provider_remove', r),
    keySet: (r) => call('tutor_key_set', r),
    keyClear: (r) => call('tutor_key_clear', r),
    keyringSet: (r) => call('tutor_keyring_set', r),
    claudeReadySet: (r) => call('tutor_claude_ready_set', r),
    slotsSet: (r) => call('tutor_slots_set', r),
    activeSet: (r) => call('tutor_active_set', r),
    modelSet: (r) => call('tutor_model_set', r),
    detectLocal: () => call('tutor_detect_local'),
    connectFound: () => call('tutor_connect_found'),
    subscriptions: () => call('tutor_subscriptions'),
    test: (r) => call('tutor_test', r),
    skillsGet: () => call('tutor_skills_get'),
    instructionSet: (r) => call('tutor_instruction_set', r),
    ask: (r, onEvent) => call('tutor_ask', r, channel<TutorEvent>(onEvent)),
    cancel: (r) => call('tutor_cancel', r),
    chatSend: (r, onEvent) => call('chat_send', r, channel<ChatEvent>(onEvent)),
    chatReady: async (r) => {
      await call('chat_ready', r)
    },
    chatRedraw: (r) => call('chat_redraw', r),
    chatCancel: async (r) => {
      await call('chat_cancel', r)
    },
    practiceFromThread: (r) => call('practice_from_thread', r),
    practiceGrade: (r) => call('practice_grade_rubric', r),
    practiceBegin: (r) => call('practice_begin', r),
    programPick: () => call('tutor_program_pick'),
    openLink: async (r) => {
      await call('open_link', r)
    },
    meterGet: () => call('tutor_meter_get'),
    draftAsk: (r, onEvent) => call('draft_ask', r, channel<DraftEvent>(onEvent)),
    generatedSave: (r) => call('generated_save', r),
    generatedDiscard: (r) => call('generated_discard', r),
    generatedList: () => call('generated_list'),
    generatedClear: (r) => call('generated_clear', r),
    pdfImport: () => call('pdf_import'),
  }
}

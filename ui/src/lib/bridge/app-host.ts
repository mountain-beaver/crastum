// What only the desktop app offers: the release check and the diagnostics file
// (desktop/src/updates.rs, desktop/src/diagnostics.rs). The browser demo has neither.
import { invoke as tauriInvoke } from '@tauri-apps/api/core'
import type { Invoke } from './native'
import type { SavedFile } from './wire'

/** The setting of the release check; the host reads the same key. */
export const UPDATES_KEY = 'atlas.updates.check'

export interface UpdateStatus {
  /** `unknown`: no answer (offline, no release yet). `off`: switched off, nothing was sent. */
  status: 'off' | 'current' | 'available' | 'unknown'
  version: string | null
  url: string | null
}

export interface AppHost {
  updateCheck(force: boolean): Promise<UpdateStatus>
  updatesOn(): Promise<boolean>
  setUpdatesOn(on: boolean): Promise<void>
  /** The host's own save dialog; null when cancelled. */
  diagnosticsExport(): Promise<SavedFile | null>
}

export function createAppHost(invoke: Invoke = tauriInvoke): AppHost {
  return {
    updateCheck: (force) => invoke('update_check', { request: { force } }),
    updatesOn: async () => (await invoke<Record<string, string>>('ui_state_load'))[UPDATES_KEY] !== 'off',
    setUpdatesOn: (on) => invoke('ui_state_put', { request: { key: UPDATES_KEY, value: on ? null : 'off' } }),
    diagnosticsExport: () => invoke('diagnostics_export'),
  }
}

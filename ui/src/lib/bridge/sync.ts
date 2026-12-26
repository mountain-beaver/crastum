// The sync commands of the desktop app (desktop/src/sync/commands.rs, docs/sync.md,
// "Commands"). The browser demo has none. Keys and the passphrase go to the host once and
// never come back.
import { Channel, invoke as tauriInvoke } from '@tauri-apps/api/core'
import type { Invoke } from './native'
import { toPortError } from './port'

export interface SyncConfig {
  /** A bucket is connected. The address stays after a disconnect. */
  configured: boolean
  endpoint: string
  bucket: string
  region: string
  /** The access is in the system keyring. */
  remembered: boolean
  keyring_available: boolean
}

export interface SyncAccess {
  endpoint: string
  bucket: string
  region: string
  access_key_id: string
  secret_access_key: string
}

export interface SyncSave extends SyncAccess {
  passphrase: string
  /** Create a vault when the bucket has none. */
  create: boolean
  remember: boolean
}

export interface SyncTest {
  /** Why the bucket cannot be used; null when it can. */
  code: string | null
  /** `none`: connecting creates a vault. `present`: its passphrase is needed. */
  vault: 'none' | 'present'
}

export interface SyncStatus {
  state: 'off' | 'idle' | 'syncing' | 'waiting' | 'attention' | 'paused_restore'
  code: string | null
  last_synced_utc: number | null
  waiting_out: number
  waiting_in: number
  /** Computers whose changes cannot be read further. */
  stopped: { device: string; code: string }[]
}

/** What a run changed on this computer: ids, no text. */
export interface SyncApplied {
  threads: string[]
  notes: string[]
  reviews: boolean
  settings: boolean
  all: boolean
}

export type SyncNotice = { event: 'status'; data: SyncStatus } | { event: 'applied'; data: SyncApplied }

export interface SyncPort {
  config(): Promise<SyncConfig>
  test(r: SyncAccess): Promise<SyncTest>
  save(r: SyncSave): Promise<SyncStatus>
  now(): Promise<SyncStatus>
  status(): Promise<SyncStatus>
  disconnect(): Promise<SyncStatus>
  /** Tells the status now and on every change, and what a run changed. */
  watch(on: (n: SyncNotice) => void): Promise<void>
}

export function createSyncPort(
  invoke: Invoke = tauriInvoke,
  channel: (on: (n: SyncNotice) => void) => unknown = (on) => new Channel<SyncNotice>(on),
): SyncPort {
  const call = async <T>(cmd: string, args?: Record<string, unknown>): Promise<T> => {
    try {
      return await invoke<T>(cmd, args)
    } catch (e) {
      throw toPortError(e)
    }
  }
  return {
    config: () => call('sync_config_get'),
    test: (request) => call('sync_test', { request }),
    save: (request) => call('sync_config_save', { request }),
    now: () => call('sync_now'),
    status: () => call('sync_status'),
    disconnect: () => call('sync_disconnect'),
    watch: (on) => call('sync_watch', { onEvent: channel(on) }),
  }
}

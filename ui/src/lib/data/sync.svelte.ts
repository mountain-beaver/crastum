// The sync as the screens see it (docs/sync.md): the status the host reports and the
// connection without its secrets. Only the desktop app has it.
import { createSyncPort, type SyncApplied, type SyncConfig, type SyncPort, type SyncSave, type SyncStatus } from '../bridge/sync'

export class Sync {
  /** Null until the host answered (and always in the browser). */
  status: SyncStatus | null = $state.raw(null)
  config: SyncConfig | null = $state.raw(null)

  constructor(readonly port: SyncPort = createSyncPort()) {}

  /** `onapplied` shows what a run changed on this computer. */
  async start(onapplied: (a: SyncApplied) => void) {
    await this.port.watch((n) => {
      if (n.event === 'status') this.status = n.data
      else onapplied(n.data)
    })
  }

  async load() {
    this.config = await this.port.config()
    this.status = await this.port.status()
  }

  /** Connects. A refusal is thrown: the form shows it in place. */
  async connect(r: SyncSave) {
    this.status = await this.port.save(r)
    this.config = await this.port.config()
  }

  async now() {
    this.status = await this.port.now()
  }

  async disconnect() {
    try {
      this.status = await this.port.disconnect()
    } finally {
      // Also after a refusal: the sync may be off although the keyring kept the access.
      this.config = await this.port.config().catch(() => this.config)
    }
  }
}

export const sync = new Sync()

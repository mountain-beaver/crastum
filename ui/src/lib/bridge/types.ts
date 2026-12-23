/** Which host this bundle was built for (see vite.config.ts). */
export type HostKind = 'web' | 'desktop'

/** How a value reached the UI. */
export type CoreSource = 'wasm' | 'native'

/** Minimal port to the Rust core. Grows in later stages (ARCHITECTURE.md §4). */
export interface CoreBridge {
  readonly source: CoreSource
  sineHeight(angleDeg: number): Promise<number>
}

export type HostBridgeFactory = () => Promise<CoreBridge>

export type BridgeErrorCode = 'bridge_missing' | 'wrong_build' | 'load_failed' | 'compute_failed'

/** Recoverable failure shown to the learner; never replaced by a silent fallback. */
export class BridgeError extends Error {
  readonly code: BridgeErrorCode
  readonly detail: string

  constructor(code: BridgeErrorCode, detail = '') {
    super(detail ? `${code}: ${detail}` : code)
    this.name = 'BridgeError'
    this.code = code
    this.detail = detail
  }
}

export function describeError(e: unknown): string {
  if (e instanceof Error) return e.message
  if (typeof e === 'object' && e !== null && 'message' in e) return String((e as { message: unknown }).message)
  return String(e)
}

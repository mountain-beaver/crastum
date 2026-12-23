// The core sample (D1): sin 55° computed by atlas-core through the host bridge. It is shown
// under the sine model and mirrored to the window title for the native smoke test.
import { BridgeError, connectBridge, describeError, type BridgeErrorCode, type CoreSource } from '../../lib/bridge'
import { formatCoordinate } from '../../lib/format'

/** Angle of the sample (the unit-circle scene starts at 55°). */
export const SAMPLE_ANGLE = 55

export type SampleState =
  | { kind: 'loading' }
  | { kind: 'ready'; value: string; source: CoreSource }
  | { kind: 'error'; code: BridgeErrorCode; detail: string }

export class CoreSample {
  state: SampleState = $state.raw({ kind: 'loading' })

  async compute(): Promise<void> {
    this.state = { kind: 'loading' }
    try {
      const bridge = await connectBridge()
      const raw = await bridge.sineHeight(SAMPLE_ANGLE)
      this.state = { kind: 'ready', value: formatCoordinate(raw), source: bridge.source }
    } catch (e) {
      const err = e instanceof BridgeError ? e : new BridgeError('compute_failed', describeError(e))
      console.error(`atlas: ${err.message}`)
      this.state = { kind: 'error', code: err.code, detail: err.detail }
    }
  }
}

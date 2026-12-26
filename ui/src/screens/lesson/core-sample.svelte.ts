// The core sample (D1): the sine of the angle on the wheel computed by atlas-core through the host
// bridge. It is shown under the sine model and mirrored to the window title for the native smoke test.
import { BridgeError, connectBridge, describeError, type BridgeErrorCode, type CoreSource } from '../../lib/bridge'
import { formatCoordinate } from '../../lib/format'

/** Angle of the sample (the unit-circle scene starts at 55°). */
export const SAMPLE_ANGLE = 55

export type SampleState =
  | { kind: 'loading' }
  | { kind: 'ready'; angle: number; value: string; source: CoreSource }
  | { kind: 'error'; code: BridgeErrorCode; detail: string }

export class CoreSample {
  state: SampleState = $state.raw({ kind: 'loading' })

  /** The angle asked for last: the answer for an earlier one is dropped. */
  angle = SAMPLE_ANGLE

  /** A value on screen stays, with its own angle, until the next one is there. */
  async compute(angle = this.angle): Promise<void> {
    this.angle = angle
    if (this.state.kind !== 'ready') this.state = { kind: 'loading' }
    try {
      const bridge = await connectBridge()
      const raw = await bridge.sineHeight(angle)
      if (angle === this.angle) this.state = { kind: 'ready', angle, value: formatCoordinate(raw), source: bridge.source }
    } catch (e) {
      if (angle !== this.angle) return
      const err = e instanceof BridgeError ? e : new BridgeError('compute_failed', describeError(e))
      console.error(`atlas: ${err.message}`)
      this.state = { kind: 'error', code: err.code, detail: err.detail }
    }
  }
}

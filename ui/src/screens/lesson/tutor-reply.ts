// A reply of the skill requests used before MVP v2, as stored threads keep it: the validated
// output or why there is none. Only read and shown (TutorMessage.svelte), never made anew.
import type { ValidatedOutput } from '../../lib/bridge/tutor'

export interface MeterLine {
  cost: 'usd' | 'local' | 'unknown'
  text: string
}

export interface TutorReply {
  requestId: string
  skill: string
  source: 'local' | 'model'
  state: 'pending' | 'streaming' | 'done' | 'interrupted' | 'failed'
  /** Reason code when failed or interrupted. */
  code: string | null
  /** Draft text streamed so far (never shown as the final reply). */
  text: string
  output: ValidatedOutput | null
  /** Who answered: the provider's label (model) or null for the local tutor. */
  provider: string | null
  model: string | null
  meter: MeterLine | null
}

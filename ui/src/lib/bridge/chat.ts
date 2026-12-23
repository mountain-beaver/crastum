// Free chat (MVP v2): the wire types of `chat_send`, `chat_approve_and_send` and
// `chat_cancel` (desktop/src/tutor/chat.rs, crates/tutor/src/chat.rs). The text is untrusted
// Markdown: the view sanitizes it. Visuals were checked by the host: scene values by
// atlas-core, plot points computed by it, SVG rebuilt from an allowlist.
import type { ChatMode, Message } from './wire'
import type { MeterRecord, NetworkLabel, Preview, Cost, ProviderKind } from './tutor'

export type { ChatMode } from './wire'

export type SceneKind = 'unit_circle' | 'vertex_form' | 'line' | 'harmonic' | 'ohm' | 'halving' | 'powers_of_two'
export type SceneLens = 'compare' | 'top' | 'projection' | 'wave'

export interface ChatHistoryTurn {
  role: 'learner' | 'tutor'
  text: string
}

export interface ChatAttachment {
  kind: 'note' | 'scene' | 'excerpt'
  label?: string
  text: string
}

/** The interactive model on the screen, as the learner left it. */
export interface SceneSnapshot {
  kind: SceneKind
  values: number[]
  lens?: SceneLens
}

export interface ChatRequest {
  /** At most 62 characters (`newRequestId('c')`); the messages are stored as `<id>.q` and `<id>.a`. */
  request_id: string
  thread_id: string
  topic_id?: string | null
  topic_title: string
  mode: ChatMode
  /** The interface language in effect: used when the message itself shows none. */
  ui_locale: 'en' | 'ru'
  message: string
  history?: ChatHistoryTurn[]
  attachment?: ChatAttachment | null
  scene_state?: SceneSnapshot | null
}

/** `y` is null where the function has no value: the curve has a gap there. */
export type PlotPoint = [x: number, y: number | null]

export type VisualBlock =
  | { kind: 'scene_update'; scene: SceneKind; params: number[]; lens?: SceneLens; start?: number; target?: number; marks: number[] }
  | { kind: 'function_plot'; title: string; expr: string; x: [number, number]; y: [number, number]; points: PlotPoint[]; table: PlotPoint[] }
  | { kind: 'svg'; title: string; svg: string }

/** A visual and its place: an offset into the reply's text, in UTF-16 units (`text.slice(0, at)`). */
export interface PlacedVisual {
  at: number
  block: VisualBlock
}

/** What was sent for a reply ("Inspect context"); none of the texts. */
export interface ContextSummary {
  provider: ProviderKind
  provider_label: string
  model: string
  mode: ChatMode
  history_turns: number
  sent_chars: number
  attachment: ChatAttachment['kind'] | null
  scene: boolean
  input_tokens: number | null
  output_tokens: number | null
  cost: Cost
}

/** `seq` is 1, 2, 3, …; `done` or `error` is the last event. `text` equals the deltas in order. */
export type ChatEvent =
  | { kind: 'delta'; seq: number; text: string }
  | ({ kind: 'visual'; seq: number } & PlacedVisual)
  | {
      kind: 'done'
      seq: number
      text: string
      visuals: PlacedVisual[]
      truncated: boolean
      provider_label: string
      model: string
      meter: MeterRecord
      context_summary: ContextSummary
    }
  | { kind: 'error'; seq: number; code: string; detail_key: string; partial_text: string }

export type ChatReply =
  /** The provider's policy asks first: show the preview, then `chatApproveAndSend`. */
  | { route: 'needs_consent'; preview: Preview; network: NetworkLabel }
  | { route: 'unavailable'; code: string }
  /** Sent and ended; `messages` are the learner's message and the reply as stored. */
  | { route: 'finished'; code: string; messages: Message[]; stored: boolean }

/** `attachment` of a stored learner message. */
export interface LearnerAttachment {
  mode: ChatMode
  attachment?: ChatAttachment
  scene?: SceneSnapshot
}

/** `attachment` of a stored reply; `code` says why it is incomplete. */
export interface ReplyAttachment {
  mode: ChatMode
  /** Who answered: the provider's label and the model. */
  model_label: string
  visuals: PlacedVisual[]
  context_summary: ContextSummary
  code?: string
  truncated?: boolean
}

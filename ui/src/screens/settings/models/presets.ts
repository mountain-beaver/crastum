// The services "Add provider" offers, and which fields the form shows for a provider. A known
// service keeps its address out of sight; a custom one shows it.
import type { KindInfo, ProviderKind } from '../../../lib/bridge/tutor'
import type { IconName } from '../../../lib/icons/icons'
import { destinationOf } from '../provider-form'

export type PresetId = 'gemini' | 'anthropic' | 'openai' | 'openrouter' | 'ollama' | 'compatible' | 'cli'

/** Which fields the provider form has. */
export interface FormShape {
  endpoint: boolean
  key: 'required' | 'optional' | 'none'
  modelRequired: boolean
  program: boolean
}

export interface Preset {
  id: PresetId
  kind: ProviderKind
  endpoint: string
  model: string
  icon: IconName
  shape: FormShape
}

const service: FormShape = { endpoint: false, key: 'required', modelRequired: false, program: false }
const local: FormShape = { endpoint: false, key: 'none', modelRequired: false, program: false }

export const PRESETS: readonly Preset[] = [
  { id: 'gemini', kind: 'openai_compatible', endpoint: 'https://generativelanguage.googleapis.com/v1beta/openai', model: 'gemini-3.6-flash', icon: 'workflow', shape: service },
  { id: 'anthropic', kind: 'anthropic', endpoint: 'https://api.anthropic.com', model: 'claude-sonnet-5-6', icon: 'workflow', shape: service },
  { id: 'openai', kind: 'openai_compatible', endpoint: 'https://api.openai.com/v1', model: 'gpt-6-luna', icon: 'workflow', shape: service },
  { id: 'openrouter', kind: 'openai_compatible', endpoint: 'https://openrouter.ai/api/v1', model: '', icon: 'workflow', shape: { ...service, modelRequired: true } },
  { id: 'ollama', kind: 'ollama', endpoint: 'http://127.0.0.1:11434', model: '', icon: 'circuit-board', shape: local },
  { id: 'compatible', kind: 'openai_compatible', endpoint: '', model: '', icon: 'box', shape: { ...service, endpoint: true, key: 'optional' } },
  { id: 'cli', kind: 'custom_cli', endpoint: '', model: '', icon: 'code-xml', shape: { ...local, program: true } },
]

/** The core spells OpenAI-compatible `open_ai_compatible`; both name one family. */
const family = (kind: ProviderKind): ProviderKind => (kind === 'open_ai_compatible' ? 'openai_compatible' : kind)

/** The spelling of a kind that the host reports. */
export function kindFor(kind: ProviderKind, kinds: readonly KindInfo[]): ProviderKind {
  return kinds.find((k) => family(k.kind) === family(kind))?.kind ?? kind
}

/** The host finds the program of a known CLI itself: the page sends no path for it. */
export function hostFindsProgram(kind: ProviderKind): boolean {
  return kind.endsWith('_cli') && kind !== 'custom_cli'
}

/** The form of a saved provider. */
export function shapeOf(kind: ProviderKind, endpoint: string): FormShape {
  if (kind === 'custom_cli') return { ...local, program: true }
  if (hostFindsProgram(kind)) return local
  const known = PRESETS.find(
    (p) => p.endpoint && family(p.kind) === family(kind) && destinationOf(p.endpoint) === destinationOf(endpoint),
  )
  if (known) return known.shape
  if (kind === 'ollama') return { ...local, endpoint: true }
  return { ...service, endpoint: true, key: kind === 'anthropic' ? 'required' : 'optional' }
}

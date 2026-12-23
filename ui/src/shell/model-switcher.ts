// Pure view data of the sidebar model switcher: one option per configured provider, the active
// provider first and the rest sorted by label.
import type { ProviderView, TutorConfig } from '../lib/bridge/tutor'
import type { ModelStatus } from '../lib/data/tutor.svelte'


/** The status in words: the dot's colour never says it alone. */
export const STATUS_KEY = {
  ready: 'shell.model.status.ready',
  attention: 'shell.model.status.attention',
  signIn: 'shell.model.status.signIn',
  failed: 'shell.model.status.failed',
  local: 'shell.model.status.local',
} as const

export interface ModelOption {
  id: string
  label: string
  kind: ProviderView['kind']
  model: string
  status: ModelStatus
  active: boolean
}

/** Maps the tutor settings to menu rows; `statusOf` tells whether a provider can answer. */
export function optionsOf(
  config: TutorConfig | null,
  statusOf: (p: ProviderView) => ModelStatus,
): ModelOption[] {
  if (!config) return []
  const activeId = config.slots.cheap ?? config.active
  return config.providers
    .map((p) => ({
      id: p.id,
      label: p.label,
      kind: p.kind,
      model: p.model,
      status: statusOf(p),
      active: p.id === activeId,
    }))
    .sort((a, b) => {
      if (a.active !== b.active) return a.active ? -1 : 1
      return a.label.localeCompare(b.label, 'en', { sensitivity: 'base' })
    })
}

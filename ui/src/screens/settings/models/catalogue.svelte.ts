import { SvelteMap } from 'svelte/reactivity'
import type { ProviderView } from '../../../lib/bridge/tutor'
import { subscriptions } from '../../../lib/data/subscriptions.svelte'

// A successful probe is valid only for this account and destination in this session.
const lists = new SvelteMap<string, { endpoint: string; kind: ProviderView['kind']; models: readonly string[] }>()

export function rememberModels(provider: ProviderView, models: readonly string[] | undefined) {
  const { id, kind, endpoint } = provider
  if (models) lists.set(id, { kind, endpoint, models })
  else lists.delete(id)
}

export function knownModels(providers: ProviderView[]) {
  const result = new Map<string, readonly string[]>()
  for (const p of providers) {
    const list = lists.get(p.id)
    const own = p.has_key ? undefined : subscriptions.of(p.kind)?.models
    if (list?.kind === p.kind && list.endpoint === p.endpoint) result.set(p.id, list.models)
    else if (own?.length) result.set(p.id, own.map((m) => m.id))
  }
  return result
}

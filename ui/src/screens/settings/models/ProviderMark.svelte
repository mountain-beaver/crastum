<script lang="ts">
  // The mark of a provider, for the panel and the switchers of the shell.
  import type { ProviderKind } from '../../../lib/bridge/tutor'
  import { tutor } from '../../../lib/data/tutor.svelte'
  import MakerMark from './MakerMark.svelte'
  import { serviceOf } from './makers'

  let { kind, label, endpoint }: { kind: ProviderKind; label: string; endpoint?: string } = $props()

  // Callers that know only kind and name: the address is that of the provider with both.
  const address = $derived(endpoint ?? tutor.config?.providers.find((p) => p.kind === kind && p.label === label)?.endpoint)
  const maker = $derived(kind === 'custom_cli' ? 'other' : serviceOf(kind, address))
</script>

<span><MakerMark {maker} {label} /></span>

<style>
  span {
    display: inline-grid;
    flex: none;
  }
</style>

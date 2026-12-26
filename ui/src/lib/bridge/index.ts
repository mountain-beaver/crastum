import { isTauri } from '@tauri-apps/api/core'
// Resolved by a Vite alias to ./web.ts or ./desktop.ts, so each bundle contains one bridge only.
import { createHostBridge, createHostPort } from '$host-bridge'
import { translated } from '../lessons/translate'
import type { ContentPort } from './port'
import { BridgeError, type CoreBridge, type HostBridgeFactory, type HostKind } from './types'

export * from './types'

/** Host flavour of this bundle, fixed at build time. */
export const HOST: HostKind = __ATLAS_HOST__

export interface ConnectEnv {
  /** True when the Tauri IPC bridge is present in this WebView. */
  hasNativeBridge: () => boolean
  createHostBridge: HostBridgeFactory
}

const defaultEnv: ConnectEnv = { hasNativeBridge: isTauri, createHostBridge }

/**
 * Connects to the core for the given host. The host is explicit: a desktop bundle
 * without the native bridge fails with `bridge_missing`, and a web bundle inside the
 * desktop app fails with `wrong_build`. There is no fallback between the two paths.
 */
export async function connectBridge(host: HostKind = HOST, env: ConnectEnv = defaultEnv): Promise<CoreBridge> {
  const native = env.hasNativeBridge()
  if (host === 'desktop' && !native) throw new BridgeError('bridge_missing')
  if (host === 'web' && native) throw new BridgeError('wrong_build')
  const bridge = await env.createHostBridge()
  const expected = host === 'desktop' ? 'native' : 'wasm'
  if (bridge.source !== expected) throw new BridgeError('wrong_build', `got ${bridge.source}`)
  return bridge
}

export interface PortEnv {
  hasNativeBridge: () => boolean
  createHostPort: () => Promise<ContentPort>
}

/**
 * Connects the content port of this host, with the same explicit host rules as the core
 * bridge: no fallback from the desktop build to the web demo or back.
 */
export async function connectPort(
  host: HostKind = HOST,
  env: PortEnv = { hasNativeBridge: isTauri, createHostPort },
): Promise<ContentPort> {
  const native = env.hasNativeBridge()
  if (host === 'desktop' && !native) throw new BridgeError('bridge_missing')
  if (host === 'web' && native) throw new BridgeError('wrong_build')
  const port = await env.createHostPort()
  const expected = host === 'desktop' ? 'native' : 'web'
  if (port.host !== expected) throw new BridgeError('wrong_build', `got ${port.host}`)
  return translated(port)
}

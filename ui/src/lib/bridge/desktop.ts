// Desktop host: typed Tauri commands implemented in desktop/src/commands.rs.
import { Channel, invoke } from '@tauri-apps/api/core'
import { createNativePort } from './native'
import type { ContentPort } from './port'
import type { TutorPort } from './tutor'
import { createNativeTutor } from './tutor-native'
import { BridgeError, describeError, type HostBridgeFactory } from './types'

export const createHostBridge: HostBridgeFactory = async () => ({
  source: 'native',
  async sineHeight(angleDeg: number) {
    try {
      return await invoke<number>('sine_height', { angleDeg })
    } catch (e) {
      throw new BridgeError('compute_failed', describeError(e))
    }
  },
})

export async function createHostPort(): Promise<ContentPort> {
  return createNativePort(invoke)
}

/** The tutor port of the desktop host (tutor commands, streaming through a Channel). */
export async function createHostTutor(_port: ContentPort, _skillsOff: () => readonly string[]): Promise<TutorPort> {
  return createNativeTutor(invoke, (onmessage) => new Channel(onmessage))
}


// The programs and Ollama of this computer, shared by the phrase and the list. One per window:
// a connection that is still being tested is shown again on the way back.
import { auto } from '../../../lib/data/auto-connect.svelte'
import { tutor } from '../../../lib/data/tutor.svelte'
import { DetectedCards } from './detected.svelte'

const reread = async () => {
  await tutor.refreshConfig()
  return tutor.config
}

export const cards = new DetectedCards({
  port: () => tutor.port,
  refresh: reread,
  config: reread,
  tested: (id, code) => tutor.noteTest(id, code),
  look: async (kind) => {
    await auto.look()
    return auto.program(kind)?.code ?? 'unavailable'
  },
  setActive: (id) => tutor.setActive(id),
})

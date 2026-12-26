// What the learner set in the models, kept for the session so that a visit to another model or
// area does not throw it away. Not persisted across reloads. The solids are a plain object the
// panel copies into its own state on mount and writes back; each topic model is a lesson thread
// of its own, so moving it here leaves the lesson alone, and a restore forgets it with the rest.
import { content } from '../../lib/bridge/content'
import type { Topic } from '../../lib/demo'
import { lessonThread, type LessonThread } from '../lesson/state.svelte'
import { DEFAULT_VIEW } from './scene'
import type { SolidKind } from './model'

const start = content.lab()

export interface LabMemory {
  solid: SolidKind
  radius: number
  height: number
  slice: number
  yaw: number
  pitch: number
  /** Key of the chosen prediction option, null before an answer or after a slider moved. */
  answer: string | null
  /** An answer was retired by a slider move and the line says so. */
  stale: boolean
}

export function startingMemory(): LabMemory {
  return {
    solid: 'cylinder',
    radius: start.radius.start,
    height: start.height.start,
    slice: start.slice.start,
    yaw: DEFAULT_VIEW.yaw,
    pitch: DEFAULT_VIEW.pitch,
    answer: null,
    stale: false,
  }
}

export const labMemory: LabMemory = startingMemory()

/** The explorer state of a topic model, created on its first visit. */
export const labThread = (topic: Topic): LessonThread => lessonThread(`lab-${topic.id}`, topic)

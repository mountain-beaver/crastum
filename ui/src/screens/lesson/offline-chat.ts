// The offline exchange of a built-in topic: the script (offline.ts) answers in the conversation
// and may move the model, exactly as a reply of a model does. Both messages are stored with the
// thread. A task started in Solo keeps it silent, as it keeps the model silent.
import { content } from '../../lib/bridge/content'
import type { PlacedVisual, SceneLens } from '../../lib/bridge/chat'
import { toPortError } from '../../lib/bridge/port'
import { data } from '../../lib/data/app.svelte'
import type { Topic } from '../../lib/demo'
import { readoutLine, snap } from './format'
import { offlineReply } from './offline'
import type { Fact } from './talk/tutor'
import { nextMessageId, type Attachment, type ChatMessage, type LessonThread } from './state.svelte'

/** Stores a message of this window; a failure is shown by the data layer and the message stays here. */
async function store(th: LessonThread, m: ChatMessage) {
  if (data.isGone(th.id)) return
  await data.call(async (port) => {
    try {
      await port.messageAppend({
        id: m.id,
        thread_id: th.id,
        kind: m.role,
        body: m.text,
        attachment: m.role === 'learner' ? (m.attachment ? { composer: m.attachment } : null) : { offline: m.offline },
        status: 'complete',
      })
    } catch (e) {
      // A question the model was refused is in the thread already: the host keeps it.
      if (m.role !== 'learner' || toPortError(e).code !== 'conflict') throw e
    }
  })
}

/** The model's values on the screen in one line (attachments, the script). */
export function currentReadout(th: LessonThread, topic: Topic): string {
  const r = topic.range
  const b = topic.id === 'slope' ? th.shift : 0
  return readoutLine(content.lesson(topic.id).scene, content.sceneState(topic.id, snap(th.value, r.step, r.min, r.max), th.shift), b)
}

/** A Solo task is open: nobody helps with it, the script neither. */
export function soloTaskOpen(th: LessonThread): boolean {
  const view = th.session?.view
  return !!view && view.mode === 'solo' && view.phase !== 'done'
}

function lensesOf(th: LessonThread): SceneLens[] {
  return th.messages.flatMap((m) => m.offline?.visuals ?? []).flatMap((v) => (v.block.kind === 'scene_update' && v.block.lens ? [v.block.lens] : []))
}

/** The point of the wheel at an angle: the row the topic's model marks as current (cos θ, sin θ). */
function sineFact(angle: number): Fact {
  const [x, y] = content.sceneState('sine', angle).rows.find((r) => r.current)?.values ?? [0, 0]
  return { x, y }
}

export interface OfflineResult {
  reply: ChatMessage
  /** The script points to the open task. */
  task: boolean
}

/** Adds the script's reply to the last question of the conversation. */
export function answerOffline(th: LessonThread, topic: Topic, question: ChatMessage, saveQuestion: boolean): OfflineResult {
  const blocked = soloTaskOpen(th)
  const r = topic.range
  const said = blocked
    ? null
    : offlineReply(question.text, {
        topic,
        value: snap(th.value, r.step, r.min, r.max),
        readout: currentReadout(th, topic),
        memory: th.memory,
        lens: th.picture.lens,
        earlier: lensesOf(th),
        facts: sineFact,
      })
  if (!said) {
    question.unsent = true
    const chat = { state: 'failed' as const, code: 'blocked_mode_tutor', label: null, visuals: [], summary: null, truncated: false }
    th.messages.push({ id: nextMessageId(), role: 'tutor', text: '', chat })
    return { reply: th.messages[th.messages.length - 1], task: false }
  }
  th.memory = said.memory
  const visuals: PlacedVisual[] = said.scene ? [{ at: said.text.length, block: said.scene }] : []
  th.messages.push({ id: nextMessageId(), role: 'tutor', text: said.text, offline: { intent: said.intent, visuals } })
  const reply = th.messages[th.messages.length - 1]
  const save = saveQuestion || question.unsent
  delete question.unsent
  void (async () => {
    if (save) await store(th, question)
    await store(th, reply)
  })()
  return { reply, task: said.task }
}

/** A message for the script: it is shown at once and answered in the same step. */
export function askOffline(th: LessonThread, topic: Topic, text: string, attachment: Attachment | null): OfflineResult {
  th.messages.push({ id: nextMessageId(), role: 'learner', text, ...(attachment ? { attachment } : {}) })
  return answerOffline(th, topic, th.messages[th.messages.length - 1], true)
}

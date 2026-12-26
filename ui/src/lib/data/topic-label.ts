// The first complete reply of an own topic asks the model once for its title, subject and the
// words it may be looked for by (D-118, D-121). Never for a built-in or a renamed topic; a
// failure says nothing: the topic keeps the title it has.
import type { ChatRequest } from '../bridge/chat'
import type { PlacesPort } from '../bridge/places'
import { newRequestId, type TutorPort } from '../bridge/tutor'
import type { ThreadSummary } from '../bridge/wire'
import { titleFrom } from '../demo'

export interface LabelDeps {
  thread(id: string): ThreadSummary | null | undefined
  places(): PlacesPort | null
  /** Reads the new title and place. */
  refresh(id: string): Promise<unknown>
  locale(): string
  /** Threads already asked for. */
  asked: { has(id: string): boolean; add(id: string): void }
}

/** Whether this finished request was the first complete reply of a topic that may be named. */
export function wantsLabel(thread: ThreadSummary | null | undefined, request: ChatRequest): boolean {
  if (!thread || thread.kind !== 'own' || thread.topic !== null) return false
  const history = request.history ?? []
  if (history.some((turn) => turn.role === 'tutor')) return false
  // Still named after its first question: the learner has not renamed it.
  const first = history.find((turn) => turn.role === 'learner')?.text ?? request.message
  return thread.title === titleFrom(first)
}

export function topicLabeller(deps: LabelDeps) {
  return async (request: ChatRequest): Promise<void> => {
    const id = request.thread_id
    const places = deps.places()
    if (!places || deps.asked.has(id) || !wantsLabel(deps.thread(id), request)) return
    deps.asked.add(id)
    try {
      const reply = await places.topicLabel({ request_id: newRequestId('l'), thread_id: id, ui_locale: deps.locale() })
      if (reply.status === 'ready') await deps.refresh(id)
    } catch {
      // Silent: nothing the learner asked for failed.
    }
  }
}

/** The tutor port, telling `after` about every chat request whose reply arrived whole. */
export function withReplyHook(port: TutorPort, after: (request: ChatRequest) => unknown): TutorPort {
  return {
    ...port,
    chatSend: async (request, onEvent) => {
      const reply = await port.chatSend(request, onEvent)
      if (reply.route === 'finished' && reply.code === 'valid') void after(request)
      return reply
    },
  }
}

// Opens a topic to work through a skill with the tutor, passing a one-time excerpt attachment.
import { router } from '../../lib/router/router.svelte'
import { lessonRequest, type Attachment } from '../lesson/state.svelte'

export function openTalkAbout(threadId: string, attachment: Attachment) {
  lessonRequest.attach = { threadId, attachment }
  router.openThread(threadId)
  // Forget the request if that topic did not open as a lesson conversation.
  if (router.area !== 'lesson' || router.threadId !== threadId) {
    lessonRequest.attach = null
  }
}

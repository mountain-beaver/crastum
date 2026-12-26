// Guided gives one question and waits for the learner's attempt (D-116). Whether it waits now is
// read from the conversation: the last message is a complete model reply that ends with a
// question. The text is untrusted model output; it is only looked at.
import type { ChatMode } from '../../lib/bridge/chat'
import { stripMarks } from '../../lib/ui/meaning'
import type { ChatMessage } from './state.svelte'

const FENCE = /^\s*(?:>\s*)*(`{3,}|~{3,})/
const LINK = /\[([^\]]*)\]\([^()\s]*\)/g
/** Emphasis, maths delimiters, quotes and brackets that can close around a question. */
const CLOSERS = /[\s*_~$"'«»“”„‘’)\]}]+$/u
const QUESTION = /[?\uff1f]$/u

/** The last line with words belongs to a code block, closed or not. */
function endsInCode(text: string): boolean {
  let fence: string | null = null
  let inCode = false
  for (const line of text.split('\n')) {
    const mark = FENCE.exec(line)?.[1]
    if (fence) {
      inCode = true
      if (mark && mark[0] === fence[0] && mark.length >= fence.length) fence = null
    } else if (mark) {
      fence = mark
      inCode = true
    } else if (line.trim()) inCode = false
  }
  return inCode
}

export function endsWithQuestion(text: string): boolean {
  if (endsInCode(text)) return false
  const words = stripMarks(text).replace(LINK, '$1').replace(CLOSERS, '')
  return QUESTION.test(words)
}

/** The tutor asked and waits: `last` is the last message of the conversation. */
export function tutorWaits(mode: ChatMode, last: ChatMessage | undefined): boolean {
  const chat = last?.role === 'tutor' ? last.chat : undefined
  return mode === 'guided' && chat?.state === 'done' && !chat.truncated && endsWithQuestion(last!.text)
}

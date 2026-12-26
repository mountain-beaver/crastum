// Quote of a finished task for "Ask about this" (A2): packs the task prompt, the learner's answer,
// the verdict, any explanation already shown on screen, and the right answer ONLY when it is
// already visible on screen. Plain data for an `excerpt` attachment, never markup.
import type { Answer, Help } from '../bridge/wire'
import { stripMarks } from '../ui/meaning'
import { MAX_ATTACHMENT, clip, printable } from '../../screens/lesson/chat.svelte'
import type { Attachment } from '../../screens/lesson/state.svelte'

export interface TaskQuoteInput {
  prompt: string
  learnerAnswer?: string | null
  verdict?: string | null
  explanation?: string | null
  /** Include only when the right answer is already shown on screen. */
  rightAnswer?: string | null
  label: string
}

const clean = (value: string | null | undefined): string => (value ? printable(stripMarks(value)).trim() : '')

/** Extracts shown explanation lines and, if revealed, the right answer from a task's help ladder. */
export function shownHelpQuote(
  help: readonly Help[],
  renderAnswer?: (answer: Answer) => string,
): { explanation: string; rightAnswer: string | null } {
  const lines: string[] = []
  let rightAnswer: string | null = null
  for (const item of help) {
    const c = item.content
    if (c.kind === 'text' || c.kind === 'example') {
      const text = clean(c.text)
      if (text) lines.push(text)
    } else if (c.kind === 'focus') {
      const text = clean(c.text)
      if (text) lines.push(text)
    } else if (c.kind === 'answer') {
      const ans = clean(renderAnswer?.(c.answer))
      if (ans) rightAnswer = ans
      for (const step of c.steps ?? []) {
        const text = clean(step)
        if (text) lines.push(text)
      }
    } else if (c.kind === 'solution') {
      const ans = clean(renderAnswer?.(c.goal as unknown as Answer))
      if (ans) rightAnswer = ans
      for (const step of c.steps ?? []) {
        const text = clean(step)
        if (text) lines.push(text)
      }
    }
  }
  return { explanation: lines.join('\n'), rightAnswer }
}

/** Builds an `excerpt` attachment describing a finished task and what the learner saw. */
export function buildTaskQuote(input: TaskQuoteInput): Attachment {
  const parts: string[] = []
  const prompt = clean(input.prompt)
  if (prompt) parts.push(`Task: ${prompt}`)
  const learner = clean(input.learnerAnswer)
  if (learner) parts.push(`My answer: ${learner}`)
  const verdict = clean(input.verdict)
  if (verdict) parts.push(`Verdict: ${verdict}`)
  const right = clean(input.rightAnswer)
  if (right) parts.push(`Right answer: ${right}`)
  const explanation = clean(input.explanation)
  if (explanation) parts.push(`Explanation:\n${explanation}`)
  return {
    kind: 'excerpt',
    label: clean(input.label) || 'Task',
    text: clip(parts.join('\n'), MAX_ATTACHMENT),
  }
}

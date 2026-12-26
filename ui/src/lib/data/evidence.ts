// The learner's reasoning and confidence on an answer (D-62). Optional, never required and
// never graded: the core stores them apart from the answer (docs/learning.md, "Evidence
// fields"). The UI collects them next to the answer, before the verdict, so confidence is
// stated before the learner knows the result (an honest calibration record).
import type { AnswerEvidence } from '../bridge/wire'

/** Longest reasoning the core accepts, in characters. */
export const MAX_REASONING = 2000
export const CONFIDENCE_LEVELS = [1, 2, 3, 4, 5] as const
export type Confidence = (typeof CONFIDENCE_LEVELS)[number]

/** What the evidence controls hold while the learner answers. */
export interface EvidenceDraft {
  confidence: Confidence | null
  reasoning: string
  /** The reasoning field is shown. */
  open: boolean
}

export function emptyEvidence(): EvidenceDraft {
  return { confidence: null, reasoning: '', open: false }
}

/**
 * The evidence to send with an answer, or undefined when there is none. Line breaks are
 * normalized and blank reasoning is left out, as the core does; text over the limit is cut
 * at a character boundary (the field already stops there).
 */
export function evidenceOf(d: EvidenceDraft | null | undefined): AnswerEvidence | undefined {
  if (!d) return undefined
  const text = [...d.reasoning.replace(/\r\n?/g, '\n')].slice(0, MAX_REASONING).join('')
  const out: AnswerEvidence = {}
  if (text.trim()) out.reasoning = text
  if (d.confidence !== null) out.confidence = d.confidence
  return out.reasoning === undefined && out.confidence === undefined ? undefined : out
}

/** The identity of a submission: the answer and its evidence (a retry must carry both). */
export function submissionKey(answer: unknown, evidence: AnswerEvidence | undefined): string {
  return JSON.stringify({ answer, evidence: evidence ?? null })
}

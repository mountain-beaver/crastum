// What a lesson is made of (docs/lessons.md). A lesson teaches with a live model and Markdown,
// written in English and Russian: any other language of the interface shows the English one. Its
// tasks are an ordinary pack that only atlas-core grades.
import type { Component } from 'svelte'
import type { Subject } from '../bridge/places'
import type { Language, PerLanguage } from '../i18n/languages'

export type { PerLanguage } from '../i18n/languages'

/** The first screen of every lesson: the model before anything is explained. */
export const START = 'start'

/** One section: which tasks come right after it. Its id is also the state the model takes. */
export interface SectionPlan<S extends string = string> {
  id: S
  tasks: readonly string[]
}

export interface SectionText {
  title: string
  /** Markdown with formulas and marks of meaning (`[[1:…]]`, `\hl{1}{…}`), 40 to 90 words. */
  text: string
  /** One small thing to do with the model, and what is said once it is done. */
  goal: { ask: string; done: string }
}

export interface LessonText<S extends string = string, R extends string = string, W = unknown> {
  /** One line under the title. */
  lead: string
  /** The puzzle and the guess the learner makes before the explanation. */
  predict: {
    title: string
    text: string
    /** Answers to tap, by the reply each one gets; left out when the guess is made in the model. */
    options?: Readonly<Partial<Record<R, string>>>
    /** The button that commits a guess made in the model. */
    commit?: string
    /** What is said after the guess; `{name}` is filled from the model. */
    replies: Readonly<Record<R, string>>
  }
  sections: Readonly<Record<S, SectionText>>
  /** Where the picture stops being true. */
  limits: string
  /** Where it is used: one concrete sentence. */
  uses: string
  /** The one sentence to keep. */
  keep: string
  /** The lesson that follows, or, with `last`, how its series ends. */
  next: { title: string; why: string; last?: true }
  /** Words drawn on the model and spoken for it. */
  words: W
}

/** The state of a live model. The page tells it which section is in view and reads the rest. */
export interface LessonModel<R extends string = string> {
  /** A section came into view (or `START`): move to the state it talks about. */
  show(scene: string): void
  /** The goal of the present scene is met. */
  readonly done: boolean
  /** The guess of the opening: what happens next is shown, and the reply is chosen. */
  guess(option?: R): { reply: R; values?: Readonly<Record<string, string>> }
  /** The page is left: stop every animation. */
  stop(): void
}

export interface Lesson<S extends string = string, R extends string = string, W = unknown, M extends LessonModel<R> = LessonModel<R>> {
  sections: readonly SectionPlan<S>[]
  text: PerLanguage<LessonText<S, R, W>>
  createModel: () => M
  view: Component<{ model: M; words: W }>
}

/** Checks one lesson against its own types and forgets them: the page needs only the shape. */
export function defineLesson<S extends string, R extends string, W, M extends LessonModel<R>>(lesson: Lesson<S, R, W, M>): Lesson {
  return lesson as unknown as Lesson
}

// ------------------------------------------------------------------ the pack in another language

/** The texts of one version of a task: the task itself, then its variants in the pack's order. */
export interface VersionText {
  prompt: string
  hint: string
  /** By option (or sequence item) key. */
  options?: Readonly<Record<string, string>>
  /** By misconception tag. */
  repairs?: Readonly<Record<string, string>>
  /** Unit after a numeric answer, when it is written differently. */
  unit?: string
  /** Words of the table of values, when the task has one; the numbers come from the pack. */
  table?: { caption: string; columns: readonly string[] }
}

export interface PackText {
  /** The revision these texts belong to: with another one the English texts are shown. */
  rev: number
  title: string
  tasks: Readonly<Record<string, { title: string; versions: readonly VersionText[] }>>
}

/** A line of the registry: enough to list a lesson without loading it. */
export interface LessonEntry {
  subject: Subject
  minutes: number
  title: PerLanguage<string>
  /** One line for a card. */
  about: PerLanguage<string>
  /** The lesson that follows, when it exists. */
  next?: string
  load: () => Promise<{ default: Lesson }>
  /** The texts of its pack in the languages it is written in besides English. */
  pack: Readonly<Partial<Record<Language, () => Promise<{ default: PackText }>>>>
}

// ------------------------------------------------------------------ the answers, worked out again

/**
 * One version of a task in `<id>/checks.ts`, written by hand and never read from the pack:
 * a number (numeric, integer), another way to the same value (expression), the key of the option
 * that follows from numbers, or null for a choice about meaning, where nothing is computed.
 */
export type Check = number | string | null | ((x: number) => number)
/** By task id: one entry per version, the task itself first. */
export type Checks = Readonly<Record<string, readonly Check[]>>

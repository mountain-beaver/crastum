// How the words of a task are shown, and how its return is worded.
//
// Before the answer a task is drawn without colour (D-117): the marks of linked meaning of a
// generated task leave only their words. A task with several versions comes back as another one
// (D-113), and only then does the app say so.
import type { InputSpec, Table } from '../bridge/wire'
import { t } from '../i18n'
import { stripMarks } from '../ui/meaning'

export function plainTable(table: Table): Table {
  return {
    ...table,
    caption: stripMarks(table.caption),
    columns: table.columns.map((c) => stripMarks(c)),
    rows: table.rows.map((r) => r.map((c) => (typeof c === 'string' ? stripMarks(c) : c))),
  }
}

/** What differs when the task comes back; null when it comes back as it is. */
export type Other = 'numbers' | 'example' | null

/** A text task, or one that shows no figure, changes its example; the rest change their numbers. */
export function otherOf(task: { varies?: boolean; prompt: string; input: InputSpec } | null | undefined): Other {
  if (!task?.varies) return null
  return task.input.kind === 'text' || !/\d/.test(task.prompt) ? 'example' : 'numbers'
}

/** For a line about several tasks: what all of them do, else nothing. */
export function commonOther(list: readonly Other[]): Other {
  return list.every((o) => o === list[0]) ? (list[0] ?? null) : null
}

/** The end of a "comes back" sentence, with its leading space; empty when there is no promise. */
export function returnTail(other: Other): string {
  if (!other) return ''
  return ` ${t(other === 'numbers' ? 'common.return.numbers' : 'common.return.example')}`
}

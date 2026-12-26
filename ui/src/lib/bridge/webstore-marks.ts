// Tasks taken out of the review in the web demo (D-135): a mark lies beside the pack, with the
// rules of the native store (crates/store/src/marks.rs). Which tasks there are is the core's.
import { bind, checkId, count, invalid, notFound, record } from './webstore-checks'
import type { PlacesPort, TaskRef, WithdrawnTask, WithdrawReason } from './places'

/** A mark stays when the task is put back: a merge must see that it was. */
export interface StoredMark {
  /** `pack/task`. */
  skill: string
  withdrawn: boolean
  reason: WithdrawReason
  updated_utc: number
}

export interface MarkData {
  task_marks: StoredMark[]
}

export interface MarksCore {
  withdrawnList(req: string): string
}

const KEYS = ['skill', 'withdrawn', 'reason', 'updated_utc']
const REASONS: readonly unknown[] = ['answer', 'unclear', 'off_topic'] satisfies WithdrawReason[]
const SKILL = /^[A-Za-z0-9._-]{1,64}\/[A-Za-z0-9._-]{1,64}$/

export function validateMarks(raw: unknown): void {
  if (!Array.isArray(raw)) throw invalid('task_marks', 'must be a list')
  const seen = new Set<string>()
  for (const v of raw) {
    const m = record(v, KEYS, 'task_mark')
    if (typeof m.skill !== 'string' || !SKILL.test(m.skill)) throw invalid('task_mark.skill', 'is not a skill')
    if (seen.has(m.skill)) throw invalid('task_mark.skill', 'is not unique')
    if (typeof m.withdrawn !== 'boolean') throw invalid('task_mark.withdrawn', 'must be true or false')
    if (!REASONS.includes(m.reason)) throw invalid('task_mark.reason', 'is not a reason')
    count('task_mark.updated_utc', m.updated_utc)
    seen.add(m.skill)
  }
}

/** The skills that are out of the review, as the core reads them. */
export const withdrawnSkills = (d: MarkData): string[] => d.task_marks.filter((m) => m.withdrawn).map((m) => m.skill)

/** A merged restore: the mark here stays, one of a skill without any comes in. */
export function mergeMarks(d: MarkData, incoming: MarkData): void {
  const known = new Set(d.task_marks.map((m) => m.skill))
  d.task_marks.push(...incoming.task_marks.filter((m) => !known.has(m.skill)))
}

interface MarkStore<D extends MarkData> {
  read<T>(f: (d: D) => T): T
  write<T>(change: (d: D) => T): T
  now(): number
}

type TaskText = TaskRef & Pick<WithdrawnTask, 'title' | 'prompt'>

export function markOps<D extends MarkData>(store: MarkStore<D>, core: MarksCore): Pick<PlacesPort, 'taskWithdraw' | 'taskRestore' | 'withdrawnList'> {
  /** The tasks among these skills that are here. */
  const texts = (withdrawn: string[]) => bind<TaskText[]>(core.withdrawnList, { withdrawn })
  const skillOf = (r: TaskRef) => {
    const skill = `${checkId('pack_id', r.pack_id)}/${checkId('task_id', r.task_id)}`
    if (texts([skill]).length === 0) throw notFound('task')
    return skill
  }
  return {
    taskWithdraw: async (r) => {
      const skill = skillOf(r)
      if (!REASONS.includes(r.reason)) throw invalid('reason', 'is not a reason')
      store.write((d) => {
        const mark = { skill, withdrawn: true, reason: r.reason, updated_utc: store.now() }
        d.task_marks = [...d.task_marks.filter((m) => m.skill !== skill), mark]
      })
    },
    taskRestore: async (r) => {
      const skill = `${checkId('pack_id', r.pack_id)}/${checkId('task_id', r.task_id)}`
      store.write((d) => {
        const mark = d.task_marks.find((m) => m.skill === skill)
        if (mark?.withdrawn) Object.assign(mark, { withdrawn: false, updated_utc: store.now() })
      })
    },
    withdrawnList: async () =>
      store.read((d) => {
        const marks = new Map(d.task_marks.map((m) => [m.skill, m]))
        return texts(withdrawnSkills(d))
          .map((t) => {
            const mark = marks.get(`${t.pack_id}/${t.task_id}`)!
            return { ...t, reason: mark.reason, withdrawn_utc: mark.updated_utc }
          })
          .sort((a, b) => b.withdrawn_utc - a.withdrawn_utc)
      }),
  }
}

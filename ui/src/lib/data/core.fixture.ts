// Unit-test fixture: the app's data on the real core (atlas-web WASM, loaded with initSync)
// and an in-memory browser storage. Answer keys come from packs/*.json, which the app never
// reads: the tests use them only to enter right answers, the core grades them.
import { readFileSync } from 'node:fs'
import * as wasm from '../wasm/pkg/atlas_web.js'
import { createWebPort, type CoreBindings, type KeyValue, type WebPort } from '../bridge/webstore'
import type { Answer, InputSpec } from '../bridge/wire'
import type { AnswerDraft } from './answer'
import { data } from './app.svelte'
import { sessionIdOf, threadIdOf } from './ids'

let loaded = false

/** The real core bindings. */
export function core(): CoreBindings {
  if (!loaded) {
    wasm.initSync({ module: readFileSync(new URL('../wasm/pkg/atlas_web_bg.wasm', import.meta.url)) })
    loaded = true
  }
  return wasm as unknown as CoreBindings
}

export class MemoryStorage implements KeyValue {
  map = new Map<string, string>()
  getItem(k: string) {
    return this.map.get(k) ?? null
  }
  setItem(k: string, v: string) {
    this.map.set(k, v)
  }
  removeItem(k: string) {
    this.map.delete(k)
  }
}

/** Starts the app's data again on an empty (or the given) browser store. */
export async function freshData(storage: MemoryStorage = new MemoryStorage()): Promise<{ port: WebPort; storage: MemoryStorage }> {
  const port = createWebPort({ core: core(), storage })
  await data.restart(port)
  return { port, storage }
}

export interface PackTask {
  id: string
  prompt: string
  answer: Record<string, unknown> & { kind: string }
}

const PACKS = new URL('../../../../packs/', import.meta.url)

export function packTasks(topic: string): PackTask[] {
  return (JSON.parse(readFileSync(new URL(`${topic}.json`, PACKS), 'utf8')) as { tasks: PackTask[] }).tasks
}

/** The right answer of a pack task in wire form. */
export function rightAnswer(task: PackTask, spec: InputSpec): Answer {
  const a = task.answer
  switch (a.kind) {
    case 'scene':
      if (spec.kind !== 'scene') throw new Error('not a scene input')
      return { kind: spec.scene, values: a.goal as number[] }
    case 'numeric':
    case 'integer':
      return { kind: a.kind, value: a.value as number } as Answer
    case 'boolean':
      return { kind: 'boolean', value: a.value as boolean }
    case 'choice':
      return { kind: 'choice', key: a.correct as string }
    case 'multi_select':
      return { kind: 'multi_select', keys: a.correct as string[] }
    case 'sequence':
      return { kind: 'sequence', keys: a.order as string[] }
    case 'expression':
      return { kind: 'expression', text: a.expr as string }
  }
  throw new Error(`unknown answer kind ${a.kind}`)
}

/** The draft a learner would leave for the right answer (scene answers are set on the scene). */
export function rightDraft(task: PackTask): AnswerDraft {
  const a = task.answer
  const d: AnswerDraft = { text: '', key: null, keys: [], order: [], bool: null }
  if (a.kind === 'numeric' || a.kind === 'integer') d.text = String(a.value)
  else if (a.kind === 'expression') d.text = a.expr as string
  else if (a.kind === 'boolean') d.bool = a.value as boolean
  else if (a.kind === 'choice') d.key = a.correct as string
  else if (a.kind === 'multi_select') d.keys = [...(a.correct as string[])]
  else if (a.kind === 'sequence') d.order = [...(a.order as string[])]
  return d
}

/** A readable answer the core grades wrong, for every non-scene kind (choices pick another option). */
export function wrongDraft(task: PackTask): AnswerDraft {
  const a = task.answer
  const d = rightDraft(task)
  const keys = ((a.options as { key: string }[] | undefined) ?? []).map((o) => o.key)
  if (a.kind === 'numeric' || a.kind === 'integer') d.text = String(Number(a.value) + 12345)
  else if (a.kind === 'expression') d.text = `(${a.expr as string}) + 12345`
  else if (a.kind === 'boolean') d.bool = !a.value
  else if (a.kind === 'choice') d.key = keys.find((k) => k !== a.correct)!
  else if (a.kind === 'multi_select') {
    const right = a.correct as string[]
    const other = keys.find((k) => !right.includes(k))
    d.keys = other ? [...right, other] : right.slice(1)
  } else if (a.kind === 'sequence') d.order = [...d.order].reverse()
  return d
}

/** Explorer slider value and second parameter for a scene goal (see lesson/session.ts). */
export function sceneSetting(topic: string, goal: number[]): { value: number; shift: number } {
  if (topic === 'parabola') return { value: goal[1], shift: goal[2] }
  if (topic === 'slope') return { value: goal[0] / 2, shift: goal[1] }
  return { value: goal[0], shift: 0 }
}

let event = 0

/** Answers the first `count` tasks of a built-in topic right through the port, then reloads. */
export async function solveTopic(port: WebPort, topic: string, count = Infinity): Promise<void> {
  const pack = (await port.packList()).find((p) => p.id === `atlas.${topic}`)!
  const thread = threadIdOf(topic)
  if (!(await port.threadList({ include_archived: true })).some((t) => t.id === thread))
    await port.threadCreate({ id: thread, subject: 'math', title: pack.title, kind: 'lesson', topic })
  for (const task of packTasks(topic).slice(0, count)) {
    const session = sessionIdOf(topic, task.id, 'guided')
    const opened = await port.sessionBegin({ thread_id: thread, session_id: session, pack_id: pack.id, pack_rev: pack.rev, task_id: task.id, mode: 'guided' })
    const out = await port.attemptSubmit({ session_id: session, client_event: `e-fixture-${++event}`, answer: rightAnswer(task, opened.view.input) })
    if (!out.receipt.correct) throw new Error(`${topic}/${task.id}: the fixture's answer was graded wrong`)
  }
  await data.reload()
}

// One pack serves every language (D-122): the core works with the English texts, and this is the
// one place where a screen gets the ones of the interface language. It wraps the content port, so lessons, Review,
// checks and the map show the same words. Texts are found by pack, revision, task, version, option
// key and misconception tag; whatever is missing stays English (lessons.test.ts fails then).
import type { ContentPort } from '../bridge/port'
import type { PlacesPort } from '../bridge/places'
import type * as W from '../bridge/wire'
import { locale } from '../i18n'
import { lessonOf, lessonOfPack } from './registry'
import type { PackText, VersionText } from './types'

interface TaskWords {
  title: string
  version: VersionText
}

type Place = { pack: string; rev: number; task: string }

/** The packs older than the lesson series: their texts lie together in ready.<language>.ts. */
const READY = new Set(['sine', 'slope', 'ohm', 'binary-search', 'harmonic', 'parabola', 'powers-of-two', 'solids'].map((id) => `atlas.${id}`))
/** Earlier revisions (packs/retired) whose first version reads as it does now: the same texts serve them. */
const EARLIER = new Set(['slope', 'parabola', 'binary-search', 'powers-of-two', 'solids', 'recursion', 'eigenvectors', 'bayes', 'probability', 'softmax'].map((id) => `atlas.${id}@1`))
const READY_TEXTS = import.meta.glob<Record<string, Readonly<Record<string, PackText>>>>(['./ready.*.ts', '!./ready.test.ts'])
/** Whether a pack comes with texts in other languages. */
const speaks = (pack: string) => READY.has(pack) || lessonOfPack(pack) !== null

/** Without a revision the caller does not know it (a list of skills); titles rarely change. */
const packText = async (pack: string, rev?: number): Promise<PackText | null> => {
  const language = locale.current
  if (language === 'en' || !speaks(pack)) return null
  try {
    const id = lessonOfPack(pack)
    // Each file of the older packs has one export: the texts by pack.
    const text = id ? (await lessonOf(id).pack[language]?.())?.default : Object.values((await READY_TEXTS[`./ready.${language}.ts`]?.()) ?? {})[0]?.[pack]
    if (!text) return null
    return rev === undefined || text.rev === rev || EARLIER.has(`${pack}@${rev}`) ? text : null
  } catch {
    return null
  }
}

async function wordsOf({ pack, rev, task }: Place, variant = 0): Promise<TaskWords | null> {
  const entry = (await packText(pack, rev))?.tasks[task]
  const version = entry?.versions[variant]
  return entry && version ? { title: entry.title, version } : null
}

const named = (list: W.ChoiceOption[], v: VersionText) => list.map((o) => ({ ...o, text: v.options?.[o.key] ?? o.text }))

function input(spec: W.InputSpec, v: VersionText): W.InputSpec {
  if (spec.kind === 'choice' || spec.kind === 'multi_select') return { ...spec, options: named(spec.options, v) }
  if (spec.kind === 'sequence') return { ...spec, items: named(spec.items, v) }
  if (spec.kind === 'numeric' && spec.unit) return { ...spec, unit: v.unit ?? spec.unit }
  return spec
}

function scene(view: W.SceneView | null, v: VersionText): W.SceneView | null {
  if (!view?.table || !v.table) return view
  return { ...view, table: { ...view.table, caption: v.table.caption, columns: [...v.table.columns] } }
}

const taskView = (task: W.TaskView, w: TaskWords | null): W.TaskView =>
  w ? { ...task, title: w.title, prompt: w.version.prompt, scene: scene(task.scene, w.version), input: input(task.input, w.version) } : task

const help = (h: W.Help, w: TaskWords | null): W.Help => (w && h.content.kind === 'text' ? { ...h, content: { ...h.content, text: w.version.hint } } : h)

const repair = (r: W.Repair | null, w: TaskWords | null): W.Repair | null => (r && w ? { ...r, repair: w.version.repairs?.[r.tag] ?? r.repair } : r)

async function opened(o: W.SessionOpened): Promise<W.SessionOpened> {
  const w = await wordsOf({ pack: o.view.pack.id, rev: o.view.pack.rev, task: o.view.task })
  if (!w) return o
  const view = { ...o.view, title: w.title, prompt: w.version.prompt, input: input(o.view.input, w.version), help: o.view.help.map((h) => help(h, w)) }
  return { ...o, view, task: taskView(o.task, w) }
}

async function summary(p: W.PackSummary): Promise<W.PackSummary> {
  const text = await packText(p.id, p.rev)
  if (!text) return p
  return { ...p, title: text.title, tasks: await Promise.all(p.tasks.map(async (task) => taskView(task, await wordsOf({ pack: p.id, rev: p.rev, task: task.id })))) }
}

/** Options of an answer key shown after a check. */
function expected(e: unknown, v: VersionText): unknown {
  if (typeof e !== 'object' || e === null) return e
  const out: Record<string, unknown> = { ...e }
  for (const key of ['options', 'items']) if (Array.isArray(out[key])) out[key] = named(out[key] as W.ChoiceOption[], v)
  return out
}

/** The same port with the texts of built-in lessons in the language on screen. */
export function translated<P extends ContentPort>(port: P): P {
  /** Where each open session is: help and receipts carry only its id. */
  const sessions = new Map<string, Place>()
  let english: Promise<Map<string, Place>> | null = null

  const seen = (o: W.SessionOpened) => {
    sessions.set(o.view.session_id, { pack: o.view.pack.id, rev: o.view.pack.rev, task: o.view.task })
    return opened(o)
  }
  const wordsAt = async (id: string): Promise<TaskWords | null> => {
    if (locale.current === 'en') return null
    if (!sessions.has(id)) await port.sessionOpen({ session_id: id }).then(seen, () => undefined)
    const place = sessions.get(id)
    return place ? wordsOf(place) : null
  }
  /** An item of a check says its pack only in a mixed one: elsewhere its English prompt tells. */
  const itemWords = async (prompt: string, source: { pack: string; rev: number } | null | undefined): Promise<TaskWords | null> => {
    if (locale.current === 'en' || (source && !speaks(source.pack))) return null
    english ??= port.packList().then((packs) => new Map(packs.filter((p) => speaks(p.id)).flatMap((p) => p.tasks.map((task) => [task.prompt, { pack: p.id, rev: p.rev, task: task.id }] as const))))
    const place = (await english).get(prompt)
    return place ? wordsOf(place) : null
  }
  const run = async (s: W.RunStatus): Promise<W.RunStatus> => {
    const w = s.current && (await itemWords(s.current.prompt, s.current.source))
    return s.current && w ? { ...s, current: { ...s.current, prompt: w.version.prompt, scene: scene(s.current.scene, w.version), input: input(s.current.input, w.version) } } : s
  }
  const detail = async (d: W.ThreadDetail): Promise<W.ThreadDetail> => {
    if (locale.current === 'en') return d
    const messages = await Promise.all(
      d.messages.map(async (m) => {
        const r = m.attachment as W.Receipt | null
        if (!m.attempt_id || !r || typeof r !== 'object' || !r.misconception) return m
        return { ...m, attachment: { ...r, misconception: repair(r.misconception, await wordsAt(r.session_id)) } }
      }),
    )
    return { ...d, messages, session: d.session && (await seen(d.session)), runs: await Promise.all(d.runs.map(run)) }
  }

  const titled = async <T extends { pack_id: string; task_id: string; title: string }>(rows: T[]): Promise<T[]> =>
    Promise.all(rows.map(async (row) => ({ ...row, title: (await packText(row.pack_id))?.tasks[row.task_id]?.title ?? row.title })))
  /** The web demo keeps folders and skills on an object of their own: its skills are named here too. */
  let own: { of: PlacesPort; as: PlacesPort } | null = null
  const places = (of: PlacesPort) => {
    if (own?.of !== of) own = { of, as: { ...of, skillList: async (r) => titled(await of.skillList(r)), withdrawnList: async () => titled(await of.withdrawnList()) } }
    return own.as
  }

  const words: Partial<ContentPort & PlacesPort> = {
    packList: async () => Promise.all((await port.packList()).map(summary)),
    labPack: async () => summary(await port.labPack()),
    threadOpen: async (r) => detail(await port.threadOpen(r)),
    sessionBegin: async (r) => seen(await port.sessionBegin(r)),
    sessionOpen: async (r) => seen(await port.sessionOpen(r)),
    solutionOffer: async (r) => seen(await port.solutionOffer(r)),
    solutionDecline: async (r) => seen(await port.solutionDecline(r)),
    hintRequest: async (r) => help(await port.hintRequest(r), await wordsAt(r.session_id)),
    solutionConfirm: async (r) => help(await port.solutionConfirm(r), await wordsAt(r.session_id)),
    attemptSubmit: async (r) => {
      const out = await port.attemptSubmit(r)
      if (!out.receipt.misconception) return out
      return { ...out, receipt: { ...out.receipt, misconception: repair(out.receipt.misconception, await wordsAt(r.session_id)) } }
    },
    runStart: async (r) => run(await port.runStart(r)),
    runStatus: async (r) => run(await port.runStatus(r)),
    runsOpen: async () => Promise.all((await port.runsOpen()).map(run)),
    runPendingSave: async (r) => run(await port.runPendingSave(r)),
    runAnswer: async (r) => run(await port.runAnswer(r)),
    mixedCheckStart: async (r) => run(await port.mixedCheckStart(r)),
    runFinish: async (r) => {
      const result = await port.runFinish(r)
      const items = await Promise.all(
        result.items.map(async (item) => {
          const w = await itemWords(item.prompt, item.source)
          return w ? { ...item, prompt: w.version.prompt, explanation: w.version.hint, expected: expected(item.expected, w.version) } : item
        }),
      )
      return { ...result, items }
    },
    reviewQueue: async (r) => {
      const queue = await port.reviewQueue(r)
      const items = await Promise.all(
        queue.items.map(async (q) => {
          const text = await packText(q.pack, q.pack_rev)
          return text ? { ...q, pack_title: text.title, task_view: taskView(q.task_view, await wordsOf({ pack: q.pack, rev: q.pack_rev, task: q.task }, q.variant)) } : q
        }),
      )
      return { ...queue, items }
    },
    reviewAnswer: async (r) => {
      const out = await port.reviewAnswer(r)
      const w = await wordsOf({ pack: r.pack_id, rev: r.pack_rev, task: r.task_id }, r.variant)
      return w ? { ...out, receipt: { ...out.receipt, explanation: w.version.hint, misconception: repair(out.receipt.misconception, w) } } : out
    },
    knowledgeMap: async (r) => {
      const map = await port.knowledgeMap(r)
      const text = await packText(map.pack, map.rev)
      return text ? { ...map, title: text.title, nodes: map.nodes.map((n) => ({ ...n, title: text.tasks[n.id]?.title ?? n.title })) } : map
    },
    skillList: async (r) => titled(await (port as unknown as PlacesPort).skillList(r)),
    withdrawnList: async () => titled(await (port as unknown as PlacesPort).withdrawnList()),
  }

  return new Proxy(port, {
    get(target, key) {
      const mine = (words as Record<PropertyKey, unknown>)[key]
      if (mine && key in target) return mine
      const value: unknown = Reflect.get(target, key, target)
      if (key === 'places' && value) return places(value as PlacesPort)
      return typeof value === 'function' ? value.bind(target) : value
    },
  })
}

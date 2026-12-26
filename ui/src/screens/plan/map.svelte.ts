// Knowledge map (D-63): one pack's tasks, laid out in the core's topological layers and
// coloured by the learner's strongest evidence. The map is the core's (`knowledgeMap`); this
// store only picks the pack and keeps the last map read.
import type { KnowledgeMap, MapCategory, PackSummary } from '../../lib/bridge/wire'
import { content } from '../../lib/bridge/content'
import { data, packIdOf } from '../../lib/data/app.svelte'
import { errorMessage } from '../../lib/data/errors'
import { topicTitle } from '../../lib/data/topic-title'
import { tutor } from '../../lib/data/tutor.svelte'
import type { IconName } from '../../lib/ui'
import { inLanguage, spoken, t, type Say } from '../../lib/i18n'
import { isLesson, LESSON_IDS, lessonOf, type LessonId } from '../../lib/lessons/registry'
import { router } from '../../lib/router/router.svelte'
import { planStore } from './plan.svelte'

/** Strongest evidence first: the order of the legend and the table. */
export const CATEGORIES: readonly MapCategory[] = ['delayed_transfer', 'first_try', 'after_retries', 'assisted', 'not_yet', 'unknown']

export const GLYPH: Record<MapCategory, IconName> = {
  delayed_transfer: 'check-check',
  first_try: 'check',
  after_retries: 'rotate-ccw',
  assisted: 'lightbulb',
  not_yet: 'circle-x',
  unknown: 'circle-dashed',
}

export const categoryName = (c: MapCategory) => t(`plan.map.cat.${c}`)

export interface MapChoice {
  pack_id: string
  rev: number
  label: string
  /** The built-in topic, for "Open lesson". */
  topic: string | null
  /** A ready lesson, which opens as its own page. */
  lesson?: LessonId
}

class MapStore {
  /** The pack to show; null picks the plan's current topic. */
  pack: string | null = $state(null)
  map: KnowledgeMap | null = $state.raw(null)
  #error: Say | null = $state.raw(null)
  get error(): string | null {
    return spoken(this.#error)
  }
  set error(say: Say | null) {
    this.#error = say
  }
  loading = $state(false)
  /** The lab pack summary (not in the pack list). */
  lab: PackSummary | null = $state.raw(null)
  #seq = 0

  /** Packs that can be mapped: the plan's topics first, the other topics, ready lessons, the lab, generated lessons. */
  get choices(): MapChoice[] {
    // Lessons of the plan come with the ready lessons below, once.
    const plan = planStore.order.filter((id) => !isLesson(id)) as readonly string[]
    const topics = content.topics().map((tp) => tp.id as string)
    const ordered = [...plan, ...topics.filter((id) => !plan.includes(id))]
    const out: MapChoice[] = []
    for (const id of ordered) {
      const p = data.pack(id)
      if (p) out.push({ pack_id: packIdOf(id), rev: p.rev, label: topicTitle(id, p.title), topic: id })
    }
    for (const id of LESSON_IDS) {
      const p = data.pack(id)
      if (p) out.push({ pack_id: p.id, rev: p.rev, label: inLanguage(lessonOf(id).title), topic: null, lesson: id })
    }
    if (this.lab) out.push({ pack_id: this.lab.id, rev: this.lab.rev, label: t('plan.map.lab'), topic: null })
    for (const g of tutor.generated.filter((x) => !x.practice)) out.push({ pack_id: g.pack_id, rev: g.rev, label: t('plan.map.generated', { title: g.title }), topic: null })
    return out
  }

  get chosen(): MapChoice | null {
    const all = this.choices
    const cur = planStore.current?.topic
    return all.find((c) => c.pack_id === this.pack) ?? all.find((c) => c.topic === cur || (!!cur && c.lesson === cur)) ?? all[0] ?? null
  }

  /** Reads the lab pack once, then the map of the chosen pack. */
  async load() {
    if (!this.lab) this.lab = await data.call((p) => p.labPack(), { quiet: true })
    const c = this.chosen
    if (!c) return
    const my = ++this.#seq
    this.loading = true
    this.error = null
    try {
      const m = await data.attempt((p) => p.knowledgeMap({ pack_id: c.pack_id, pack_rev: c.rev }))
      if (my === this.#seq) this.map = m
    } catch (e) {
      if (my === this.#seq) this.error = () => errorMessage(e).body
    } finally {
      if (my === this.#seq) this.loading = false
    }
  }

  choose(packId: string) {
    this.pack = packId
    void this.load()
  }

  /** Forgets the map and the choice (after a restore): the restored profile has its own evidence. */
  reset() {
    this.#seq++
    this.pack = null
    this.map = null
    this.error = null
    this.loading = false
  }

  /** Opens the map of a pack from elsewhere (the lesson header). */
  open(packId: string) {
    this.pack = packId
    this.map = null
    router.go('plan', 'map')
  }
}

export const mapStore = new MapStore()

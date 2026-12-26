// The solids lab through atlas-core (stage 04): the measurements and the slice table come
// from `labReading`, and the prediction is the pack task `predict-cone` of `atlas.solids`,
// answered in an ordinary session and graded by the core. Nothing here computes a verdict.
// The prediction is kept with the lab's thread `t-solids` (topic `solids`). A solved session
// takes no more answers, so a new prediction after the numbers changed opens the next round,
// a fresh session of the same task ("start a new one for more practice", core SessionError).
import { sessionRev } from '../../lib/data/session-rev'
import type { Answer, LabControls, LabReading, Receipt, SessionView, TaskView } from '../../lib/bridge/wire'
import { data, threadIdOf } from '../../lib/data/app.svelte'
import { errorMessage } from '../../lib/data/errors'
import { submissionKey } from '../../lib/data/evidence'
import { SubmitGate } from '../../lib/data/submit'
import { spoken, t, type Say } from '../../lib/i18n'

export const LAB_TOPIC = 'solids'
export const LAB_PACK = 'atlas.solids'
export const PREDICT_TASK = 'predict-cone'
const BASE_SESSION = `s-${LAB_TOPIC}.${PREDICT_TASK}.guided`

/** Session id of a prediction round: the first is the plain id, then `-2`, `-3`, … */
export const roundSessionId = (round: number) => (round <= 1 ? BASE_SESSION : `${BASE_SESSION}-${round}`)

/**
 * Readings of the current controls, kept per request so a late reply never wins. `request` asks
 * at most once per animation frame (a slider drag fires far more input events than the screen
 * can show); a failed reading clears the old numbers, so a value never stays beside controls it
 * was not computed for.
 */
export class LabReadings {
  reading: LabReading | null = $state.raw(null)
  #error: Say | null = $state.raw(null)
  get error(): string | null {
    return spoken(this.#error)
  }
  set error(say: Say | null) {
    this.#error = say
  }
  /** A request is out or waiting: the reading on screen may be older than the controls. */
  pending = $state(false)
  #seq = 0
  #last: LabControls | null = null
  #next: LabControls | null = null
  #frame = 0
  readonly #raf: (f: () => void) => number
  readonly #cancel: (id: number) => void

  constructor(raf: (f: () => void) => number = (f) => requestAnimationFrame(f), cancel: (id: number) => void = (id) => cancelAnimationFrame(id)) {
    this.#raf = raf
    this.#cancel = cancel
  }

  /** The newest controls are read in the next frame; the ones before them in the same frame are dropped. */
  request(c: LabControls) {
    this.#next = c
    this.pending = true
    if (this.#frame) return
    this.#frame = this.#raf(() => {
      this.#frame = 0
      const next = this.#next
      this.#next = null
      if (next) void this.read(next)
    })
  }

  async read(c: LabControls) {
    const my = ++this.#seq
    this.#last = c
    this.pending = true
    try {
      const r = await data.attempt((p) => p.labReading(c))
      if (my === this.#seq) {
        this.reading = r
        this.error = null
      }
    } catch (e) {
      if (my === this.#seq) {
        this.reading = null
        this.error = () => errorMessage(e).body
      }
    } finally {
      if (my === this.#seq) this.pending = false
    }
  }

  /** Reads the last controls again (after a failure). */
  retry() {
    if (this.#last) void this.read(this.#last)
  }

  /** Drops what is waiting and what is out (the panel is closing). */
  stop() {
    if (this.#frame) this.#cancel(this.#frame)
    this.#frame = 0
    this.#next = null
    this.#seq++
  }
}

class LabPrediction {
  task: TaskView | null = $state.raw(null)
  rev = 1
  session: SessionView | null = $state.raw(null)
  /** The core's receipt for the answer on screen. */
  receipt: Receipt | null = $state.raw(null)
  /** Volumes of both solids for the radius and height the answer was given for. */
  volumes: { cylinder: number; cone: number } | null = $state.raw(null)
  busy = $state(false)
  #error: Say | null = $state.raw(null)
  get error(): string | null {
    return spoken(this.#error)
  }
  set error(say: Say | null) {
    this.#error = say
  }
  /** The question is being read, or could not be (shown with a retry). */
  loading = $state(false)
  #loadError: Say | null = $state.raw(null)
  get loadError(): string | null {
    return spoken(this.#loadError)
  }
  set loadError(say: Say | null) {
    this.#loadError = say
  }
  readonly gate = new SubmitGate()
  /** Counts resets: an answer sent before one is dropped when it returns. */
  #gen = 0
  /** Counts retires: a verdict for numbers that changed while it was graded is not shown. */
  #numbers = 0

  /** The question and its options, from the lab pack. */
  async load() {
    if (this.task || this.loading) return
    this.loading = true
    this.loadError = null
    try {
      const pack = await data.attempt((p) => p.labPack())
      this.rev = pack.rev
      this.task = pack.tasks.find((x) => x.id === PREDICT_TASK) ?? null
      if (!this.task) this.loadError = () => t('lab.predict.missing')
    } catch (e) {
      this.loadError = () => errorMessage(e).body
    } finally {
      this.loading = false
    }
  }

  /** Rounds already used: the lab thread's distinct sessions of this task. */
  #rounds(): number {
    const msgs = data.details[threadIdOf(LAB_TOPIC)]?.messages ?? []
    const ids = new Set<string>()
    for (const m of msgs) {
      const r = m.attachment as Receipt | null
      if (r && typeof r === 'object' && typeof r.session_id === 'string' && r.session_id.startsWith(BASE_SESSION)) ids.add(r.session_id)
    }
    return ids.size
  }

  async #open(gen: number): Promise<SessionView> {
    if (this.session && !this.session.solved) return this.session
    await data.topicThread(LAB_TOPIC, t('lab.thread'), 'math')
    // A solved session (here, or found after a restart) moves to the next round.
    let round = Math.max(1, this.#rounds())
    for (;;) {
      const rev = await sessionRev(roundSessionId(round), this.rev)
      const opened = await data.attempt((p) =>
        p.sessionBegin({ thread_id: threadIdOf(LAB_TOPIC), session_id: roundSessionId(round), pack_id: LAB_PACK, pack_rev: rev, task_id: PREDICT_TASK, mode: 'guided' }),
      )
      if (!opened.view.solved) {
        // A session opened for a profile that was replaced meanwhile is not kept.
        if (gen === this.#gen) {
          this.session = opened.view
          this.gate.reset()
        }
        return opened.view
      }
      round++
    }
  }

  /** Sends the chosen option; the core grades it. `controls` names the numbers it was given for. */
  async choose(key: string, controls: Omit<LabControls, 'shape' | 'slice_percent'>) {
    if (this.busy) return
    const answer: Answer = { kind: 'choice', key }
    // The same option for the same numbers is graded once: the verdict on screen stays, and
    // only the volumes are read again if they failed.
    if (this.gate.graded(submissionKey(answer, undefined))) {
      if (this.receipt && !this.volumes) await this.#readAgain(controls)
      return
    }
    const gen = this.#gen
    const numbers = this.#numbers
    this.busy = true
    this.error = null
    // The verdict on screen belongs to the earlier answer: it goes before the new one is sent.
    this.receipt = null
    this.volumes = null
    try {
      const s = await this.#open(gen)
      if (gen !== this.#gen) return
      const out = await this.gate.run(submissionKey(answer, undefined), (event) =>
        data.attempt((p) => p.attemptSubmit({ session_id: s.session_id, client_event: event, answer })),
      )
      // An answer for a profile that was replaced meanwhile, or for numbers that changed while
      // it was graded, is not shown (it is recorded; the new numbers need a new prediction).
      if (!out || gen !== this.#gen || numbers !== this.#numbers) return
      // The answer is recorded: keep that apart from the volumes that explain it, so a failed
      // reading never leaves the session looking open when the core has solved it.
      this.receipt = out.receipt
      if (out.receipt.solved) this.session = { ...s, solved: true }
      void data.refresh(threadIdOf(LAB_TOPIC)).catch(() => undefined)
      await this.#read(controls, gen, numbers)
    } catch (e) {
      if (gen === this.#gen) this.error = () => errorMessage(e).body
    } finally {
      if (gen === this.#gen) this.busy = false
    }
  }

  /** Volumes of both solids for the numbers the answer was given for. */
  async #read(controls: Omit<LabControls, 'shape' | 'slice_percent'>, gen: number, numbers: number) {
    const [cyl, cone] = await Promise.all(
      (['cylinder', 'cone'] as const).map((shape) => data.attempt((p) => p.labReading({ shape, ...controls, slice_percent: 0 }))),
    )
    if (gen !== this.#gen || numbers !== this.#numbers) return
    this.volumes = { cylinder: cyl.measurements.volume_in_pi_cm3 * Math.PI, cone: cone.measurements.volume_in_pi_cm3 * Math.PI }
  }

  /** The answer is graded but its volumes could not be read: read them again. */
  async #readAgain(controls: Omit<LabControls, 'shape' | 'slice_percent'>) {
    const gen = this.#gen
    this.busy = true
    this.error = null
    try {
      await this.#read(controls, gen, this.#numbers)
    } catch (e) {
      if (gen === this.#gen) this.error = () => errorMessage(e).body
    } finally {
      if (gen === this.#gen) this.busy = false
    }
  }

  /** The answer no longer matches the numbers (a slider moved, Reset). */
  retire() {
    this.receipt = null
    this.volumes = null
    this.#numbers++
    // New numbers: the same option is a new prediction (a kept event stays for a retry).
    this.gate.forget()
  }

  /** Forgets the session and the answer (after a restore): the restored profile may hold neither. */
  reset() {
    this.#gen++
    this.session = null
    this.receipt = null
    this.volumes = null
    this.busy = false
    this.error = null
    this.gate.reset()
  }
}

export const prediction = new LabPrediction()

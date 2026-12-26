// The lab's store on the real core: readings asked once per frame, failures shown instead of
// stale numbers, the prediction's loading and answered states (review 04ui U2, U3, U6, U10,
// U13, S4).
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { WebPort } from '../../lib/bridge/webstore'
import { freshData } from '../../lib/data/core.fixture'
import { LabReadings, prediction } from './core.svelte'

let port: WebPort
beforeEach(async () => {
  ;({ port } = await freshData())
  prediction.reset()
  prediction.task = null
  prediction.loadError = null
})

const controls = { shape: 'cone' as const, radius_cm: 3, height_cm: 4, slice_percent: 50 }

/** A frame clock the test advances by hand. */
function frames() {
  const queue: (() => void)[] = []
  return { raf: (f: () => void) => queue.push(f), cancel: () => queue.splice(0), run: () => queue.splice(0).forEach((f) => f()), size: () => queue.length }
}

describe('lab readings', () => {
  it('U13: many input events in one frame make one request, for the newest controls', async () => {
    const spy = vi.spyOn(port, 'labReading')
    const f = frames()
    const r = new LabReadings(f.raf, f.cancel)
    for (let radius = 1; radius <= 40; radius++) r.request({ ...controls, radius_cm: radius / 10 + 1 })
    expect(spy).not.toHaveBeenCalled()
    expect(f.size()).toBe(1)
    expect(r.pending).toBe(true)
    f.run()
    await vi.waitFor(() => expect(r.pending).toBe(false))
    expect(spy).toHaveBeenCalledTimes(1)
    expect(spy.mock.calls[0][0].radius_cm).toBeCloseTo(5)
    expect(r.reading?.measurements.volume_in_pi_cm3).toBeGreaterThan(0)
  })

  it('U2: a failed reading clears the old numbers, says why, and can be retried', async () => {
    const r = new LabReadings()
    await r.read(controls)
    expect(r.reading).not.toBeNull()
    const spy = vi.spyOn(port, 'labReading').mockRejectedValueOnce(new Error('down'))
    await r.read({ ...controls, radius_cm: 4 })
    expect(r.reading).toBeNull()
    expect(r.error).toBeTruthy()
    expect(r.pending).toBe(false)
    r.retry()
    await vi.waitFor(() => expect(r.reading).not.toBeNull())
    expect(spy).toHaveBeenLastCalledWith({ ...controls, radius_cm: 4 })
    expect(r.error).toBeNull()
  })

  it('a late reply for older controls is dropped, and a stopped reader asks nothing more', async () => {
    const f = frames()
    const r = new LabReadings(f.raf, f.cancel)
    r.request(controls)
    r.stop()
    expect(f.size()).toBe(0)
    const spy = vi.spyOn(port, 'labReading')
    f.run()
    expect(spy).not.toHaveBeenCalled()
  })
})

describe('lab prediction', () => {
  it('U6: a question that cannot be read shows its error and loads again on retry', async () => {
    vi.spyOn(port, 'labPack').mockRejectedValueOnce(new Error('down'))
    await prediction.load()
    expect(prediction.task).toBeNull()
    expect(prediction.loadError).toBeTruthy()
    expect(prediction.loading).toBe(false)
    await prediction.load()
    expect(prediction.task?.id).toBe('predict-cone')
    expect(prediction.loadError).toBeNull()
  })

  it('U3: the earlier verdict is gone while the next answer is graded', async () => {
    await prediction.load()
    const options = prediction.task!.input.kind === 'choice' ? prediction.task!.input.options : []
    await prediction.choose(options[0].key, { radius_cm: 3, height_cm: 4 })
    expect(prediction.receipt).not.toBeNull()
    const real = port.attemptSubmit.bind(port)
    let release!: () => void
    const held = new Promise<void>((r) => (release = r))
    vi.spyOn(port, 'attemptSubmit').mockImplementation(async (r) => {
      await held
      return real(r)
    })
    const second = prediction.choose(options[1].key, { radius_cm: 3, height_cm: 4 })
    expect(prediction.busy).toBe(true)
    expect(prediction.receipt).toBeNull()
    expect(prediction.volumes).toBeNull()
    // A click while this one is out is not taken.
    await prediction.choose(options[2].key, { radius_cm: 3, height_cm: 4 })
    release()
    await second
    expect(prediction.receipt).not.toBeNull()
  })

  it('U10: a failed volume lookup keeps the recorded answer and the solved session', async () => {
    await prediction.load()
    const right = prediction.task!.input.kind === 'choice' ? prediction.task!.input.options : []
    // Find the option the core grades as right with a throw-away round on the real store.
    let solvedKey: string | null = null
    for (const o of right) {
      prediction.reset()
      await prediction.choose(o.key, { radius_cm: 3, height_cm: 4 })
      if (prediction.receipt?.solved) {
        solvedKey = o.key
        break
      }
    }
    expect(solvedKey).not.toBeNull()
    // The next round, with the lookup failing after the answer went through.
    prediction.reset()
    vi.spyOn(port, 'labReading').mockRejectedValue(new Error('down'))
    await prediction.choose(solvedKey!, { radius_cm: 3, height_cm: 4 })
    expect(prediction.receipt?.solved).toBe(true)
    expect(prediction.session?.solved).toBe(true)
    expect(prediction.volumes).toBeNull()
    expect(prediction.error).toBeTruthy()
  })

  it('S4: a restore drops the session, the answer and the error', async () => {
    await prediction.load()
    const options = prediction.task!.input.kind === 'choice' ? prediction.task!.input.options : []
    await prediction.choose(options[0].key, { radius_cm: 3, height_cm: 4 })
    expect(prediction.session).not.toBeNull()
    prediction.error = 'old'
    prediction.reset()
    expect(prediction.session).toBeNull()
    expect(prediction.receipt).toBeNull()
    expect(prediction.volumes).toBeNull()
    expect(prediction.error).toBeNull()
    expect(prediction.busy).toBe(false)
  })

  it('L1: an answer that returns after a restore is not shown', async () => {
    await prediction.load()
    const options = prediction.task!.input.kind === 'choice' ? prediction.task!.input.options : []
    const real = port.attemptSubmit.bind(port)
    let release!: () => void
    const held = new Promise<void>((r) => (release = r))
    vi.spyOn(port, 'attemptSubmit').mockImplementation(async (r) => {
      const out = await real(r)
      await held
      return out
    })
    const answering = prediction.choose(options[0].key, { radius_cm: 3, height_cm: 4 })
    expect(prediction.busy).toBe(true)
    prediction.reset()
    release()
    await answering
    expect(prediction.receipt).toBeNull()
    expect(prediction.session).toBeNull()
    expect(prediction.volumes).toBeNull()
    expect(prediction.error).toBeNull()
    expect(prediction.busy).toBe(false)
  })
})

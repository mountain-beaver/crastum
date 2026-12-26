// A value shown at the press, before the store has taken it. Writes of one key run one after
// another; when the last of them is done the screen shows what the store really holds, so a
// refused write rolls back.
export class Optimistic<T> {
  #lanes = new Map<string, { stored: T; shown: T; tail: Promise<unknown>; pending: number }>()

  /** What the screen shows for `key` while writes are on their way. */
  shown(key: string): T | undefined {
    return this.#lanes.get(key)?.shown
  }

  /** `write` may return what was really stored, when the store changes the value. */
  set(key: string, value: T, current: T, show: (v: T) => void, write: (v: T) => Promise<T | void>): Promise<void> {
    const lane = this.#lanes.get(key) ?? { stored: current, shown: current, tail: Promise.resolve(), pending: 0 }
    this.#lanes.set(key, lane)
    lane.shown = value
    lane.pending += 1
    show(value)
    const run = lane.tail.catch(() => undefined).then(async () => {
      lane.stored = (await write(value)) ?? value
    })
    lane.tail = run
    return run.finally(() => {
      lane.pending -= 1
      if (lane.pending) return
      this.#lanes.delete(key)
      show(lane.stored)
    })
  }
}

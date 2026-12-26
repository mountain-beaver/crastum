// Topics on screen whose creation is still on its way. A call that names one waits here.
const pending = new Map<string, Promise<boolean>>()
const refused = new Set<string>()

export const newTopics = {
  pending: (id: string): boolean => pending.has(id),
  /** True once the topic is in the store (or never was on its way), false when it was refused. */
  stored: (id: string): Promise<boolean> => pending.get(id) ?? Promise.resolve(!refused.has(id)),
  track(id: string, work: Promise<boolean>): Promise<boolean> {
    const done = work.then((ok) => {
      pending.delete(id)
      if (!ok) refused.add(id)
      return ok
    })
    pending.set(id, done)
    return done
  },
}

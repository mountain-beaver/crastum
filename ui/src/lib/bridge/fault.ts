// Test-only fault injection for the content port (stage 06). It lets a browser test make one
// call of the port fail, to exercise the error lines with a Retry (U5 plan graph, U6
// calibration, U7 lab). It exists only in a build made with `vite build --mode e2e`: in every
// other build `__ATLAS_FAULT_HOOK__` is the literal `false`, the bundler drops the code
// below, so no release bundle carries it.
//
// Page address: `?atlas_fault=planGraph:1,calibration:1,labReading,labPack:2`. A name alone
// fails every call; `name:n` fails the next n calls, then the call goes through. The page
// object `window.__atlasFault` has `clear()` (the next call goes through), `left()` (failures still to come per call)
// and `calls()` (how many times each named call reached the port, failed or not: a test uses it to
// see that a Retry really calls the port again).
import { PortError, type ContentPort } from './port'

/** Calls of the port a test may fail. */
export const FAULT_CALLS = ['planGraph', 'calibration', 'knowledgeMap', 'labPack', 'labReading'] as const

/** Parses the query value into the calls to fail and how many times (Infinity: always). */
export function parseFaults(query: string): Map<string, number> {
  const out = new Map<string, number>()
  const value = new URLSearchParams(query).get('atlas_fault')
  for (const part of (value ?? '').split(',')) {
    const [name, n] = part.trim().split(':')
    if (!name || !(FAULT_CALLS as readonly string[]).includes(name)) continue
    const count = n === undefined ? Infinity : Number.parseInt(n, 10)
    if (Number.isFinite(count) || n === undefined) out.set(name, count > 0 ? count : 0)
  }
  return out
}

/** The address as the page was opened: the router removes the query from the address bar later. */
const OPENED_WITH = __ATLAS_FAULT_HOOK__ && typeof location !== 'undefined' ? location.search : ''

/** Only the test build wraps the port; in any other build this is the identity. */
export function withFaults(port: ContentPort): ContentPort {
  return __ATLAS_FAULT_HOOK__ ? faultPort(port, OPENED_WITH) : port
}

/** Wraps a port so the faults named in `query` make those calls fail with a retryable `internal` error. */
export function faultPort(port: ContentPort, query: string): ContentPort {
  const left = parseFaults(query)
  if (left.size === 0) return port
  const named = new Set(left.keys())
  const calls = new Map<string, number>()
  const g = globalThis as { __atlasFault?: unknown }
  g.__atlasFault = {
    clear: () => left.clear(),
    left: () => Object.fromEntries(left),
    calls: () => Object.fromEntries(calls),
  }
  return new Proxy(port, {
    get(target, prop, receiver) {
      const v = Reflect.get(target, prop, receiver)
      if (typeof prop !== 'string' || typeof v !== 'function' || !named.has(prop)) return v
      return (...args: unknown[]) => {
        calls.set(prop, (calls.get(prop) ?? 0) + 1)
        const n = left.get(prop) ?? 0
        if (n > 0) {
          left.set(prop, n - 1)
          return Promise.reject(new PortError({ code: 'internal', message: `injected fault: ${prop}`, retryable: true }))
        }
        return (v as (...a: unknown[]) => unknown).apply(target, args)
      }
    },
  })
}

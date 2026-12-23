// Loads the real atlas-web module produced by automation/build-wasm.sh.
import { readFileSync } from 'node:fs'
import { beforeAll, describe, expect, it } from 'vitest'
import { coreVersion, initSync, sineHeight } from './pkg/atlas_web.js'

beforeAll(() => {
  const bytes = readFileSync(new URL('./pkg/atlas_web_bg.wasm', import.meta.url))
  initSync({ module: bytes })
})

describe('atlas-web WASM', () => {
  it('returns exact anchors', () => {
    expect([0, 90, 180, 270, 360].map(sineHeight)).toEqual([0, 1, 0, -1, 0])
  })

  it('matches the table value at 55 degrees', () => {
    expect(sineHeight(55)).toBeCloseTo(0.8191520442889918, 15)
  })

  it('throws on non-finite angles', () => {
    expect(() => sineHeight(Number.NaN)).toThrow(/finite/)
    expect(() => sineHeight(Number.POSITIVE_INFINITY)).toThrow(/finite/)
  })

  it('reports the core version', () => {
    expect(coreVersion()).toMatch(/^\d+\.\d+\.\d+$/)
  })
})

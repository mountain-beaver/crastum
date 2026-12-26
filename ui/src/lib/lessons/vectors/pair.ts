// Two coordinates as a learner writes them: with a decimal comma the parts are split by a semicolon.
import { short } from '../kit/format'
import type { Vec } from './plane'

export function pair(v: Vec, digits = 1): string {
  const split = short(0.5).includes(',') ? '; ' : ', '
  return `(${short(v[0], digits)}${split}${short(v[1], digits)})`
}

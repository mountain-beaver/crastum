// Numbers of this lesson that may be very small or large, in the language on screen.
import { short } from '../kit/format'

/** Two meaningful digits however small the number is. */
export function tiny(v: number): string {
  if (Math.abs(v) >= 100) return short(v, 0)
  if (Math.abs(v) >= 0.1 || v === 0) return short(v, 2)
  return short(v, Math.min(12, 1 - Math.floor(Math.log10(Math.abs(v)))))
}

/** A negative factor stands in brackets after the dot. */
export const factor = (v: number): string => (v < 0 ? `(${short(v, 2)})` : short(v, 2))

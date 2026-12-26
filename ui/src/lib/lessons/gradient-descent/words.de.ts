import type { Words } from './words'

const after = (n: number) => `Nach ${n === 1 ? 'einem Schritt' : `${n} Schritten`}`

export const de: Words = {
  curve: 'Der Verlust für jede Stellung des Reglers. Zieh die Kugel oder nutze die Pfeiltasten.',
  map: 'Der Verlust für zwei Regler, von oben gesehen. Zieh den Punkt oder nutze die Pfeiltasten.',
  loss: 'Verlust',
  knob: 'Regler w',
  knobAt: (w) => `w = ${w}`,
  slope: (s) => `Steigung ${s}`,
  size: 'Schrittweite η',
  step: 'Schritt',
  run: 'Loslassen',
  again: 'Von vorn',
  stepButton: 'Ein Schritt',
  steps: 'Schritte',
  gone: 'weg',
  start: 'Start',
  deepest: 'tiefste Stelle',
  otherValley: 'nur das nächste Tal',
  gradient: 'Gradient',
  spotAt: (a, b) => `a = ${a}, b = ${b}`,
  said: ({ w, slope, steps }) => `${steps ? `${after(steps)}: ` : ''}w = ${w}, Steigung ${slope}.`,
  saidGone: (steps) => `${after(steps)} hat die Kugel das Bild verlassen. Der Verlust wächst weiter.`,
  saidMap: ({ a, b, steps }) => `${steps ? `${after(steps)}: ` : ''}a = ${a}, b = ${b}.`,
  fog: 'Nebel. Nur der Boden rund um die Kugel ist sichtbar. Nach rechts geht es bergab.',
}

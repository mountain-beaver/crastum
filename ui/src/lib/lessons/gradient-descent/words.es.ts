// Spanish words on the model. Functions take numbers already written in the language on screen.
import type { Words } from './words'

const pasos = (n: number) => `${n} ${n === 1 ? 'paso' : 'pasos'}`

export const es: Words = {
  curve: 'La pérdida en cada posición del dial. Arrastra la bola o usa las flechas del teclado.',
  map: 'La pérdida con dos diales, vista desde arriba. Arrastra el punto o usa las flechas del teclado.',
  loss: 'pérdida',
  knob: 'Dial w',
  knobAt: (w) => `w = ${w}`,
  slope: (s) => `pendiente ${s}`,
  size: 'Tamaño del paso η',
  step: 'paso',
  run: 'Soltar',
  again: 'Reiniciar',
  stepButton: 'Dar un paso',
  steps: 'Pasos',
  gone: 'fuera',
  start: 'inicio',
  deepest: 'el punto más bajo',
  otherValley: 'solo el más cercano',
  gradient: 'gradiente',
  spotAt: (a, b) => `a = ${a}; b = ${b}`,
  said: ({ w, slope, steps }) => `${steps ? `Tras ${pasos(steps)}: ` : ''}w = ${w}; pendiente ${slope}.`,
  saidGone: (steps) => `Tras ${pasos(steps)}, la bola se ha salido del dibujo. La pérdida sigue creciendo.`,
  saidMap: ({ a, b, steps }) => `${steps ? `Tras ${pasos(steps)}: ` : ''}a = ${a}; b = ${b}.`,
  fog: 'Niebla. Solo se ve el suelo alrededor de la bola. Hacia la derecha baja.',
}

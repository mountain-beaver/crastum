// Brazilian Portuguese words on the model.
import type { Words } from './words'

const steps = (n: number) => (n === 1 ? 'passo' : 'passos')

export const ptBR: Words = {
  curve: 'O erro em cada posição do botão. Arraste a bolinha ou use as setas do teclado.',
  map: 'O erro para dois botões, visto de cima. Arraste o ponto ou use as setas do teclado.',
  loss: 'erro',
  knob: 'Botão w',
  knobAt: (w) => `w = ${w}`,
  slope: (s) => `inclinação ${s}`,
  size: 'Tamanho do passo η',
  step: 'passo',
  run: 'Soltar',
  again: 'Recomeçar',
  stepButton: 'Dar um passo',
  steps: 'Passos',
  gone: 'sumiu',
  start: 'partida',
  deepest: 'o lugar mais baixo',
  otherValley: 'só o vale mais perto',
  gradient: 'gradiente',
  spotAt: (a, b) => `a = ${a}, b = ${b}`,
  said: (s) => `${s.steps ? `Depois de ${s.steps} ${steps(s.steps)}: ` : ''}w = ${s.w}, inclinação ${s.slope}.`,
  saidGone: (n) => `Depois de ${n} ${steps(n)}, a bolinha saiu do desenho. O erro continua crescendo.`,
  saidMap: (s) => `${s.steps ? `Depois de ${s.steps} ${steps(s.steps)}: ` : ''}a = ${s.a}, b = ${s.b}.`,
  fog: 'Neblina. Só dá para ver o chão em volta da bolinha. Para a direita, ele desce.',
}

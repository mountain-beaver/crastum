// The sine wheel (screens/lesson/studio/Stage.svelte): its controls, and the pick it sends to the chat.
import type english from '../en/studio'
import type { Translated } from '../types'

export default {
  // Picks (suggested replies, sent as the learner's words)
  'lesson.studio.pick.here': 'E aqui?',

  // The wheel
  'lesson.studio.stage.wheel': 'Roda-gigante',
  'lesson.studio.stage.circle': 'Círculo trigonométrico',
  'lesson.studio.stage.reading': 'sin {angle}°',
  'lesson.studio.stage.cos': 'cos {angle}° {rel} {value}',
  'lesson.studio.stage.radius': 'Raio = 1',
  'lesson.studio.stage.label': 'Ângulo de {angle} graus, altura {value}. Arraste o ponto ou use o controle deslizante.',
  'lesson.studio.stage.expand': 'Ampliar laboratório',
  'lesson.studio.stage.lab': 'Laboratório do seno',
  'lesson.studio.stage.collapse': 'Fechar laboratório',
  'lesson.studio.stage.pause': 'Pausar',
  'lesson.studio.stage.playPair': 'Animar comparação',
  'lesson.studio.stage.playTurn': 'Dar uma volta',
  'lesson.studio.stage.rewind': 'Voltar ao início',
  'lesson.studio.stage.slider': 'Ângulo em graus',
  'lesson.studio.stage.number': 'Definir ângulo',
  'lesson.studio.stage.explain': 'Explicar {angle}° no chat',
} satisfies Translated<typeof english>

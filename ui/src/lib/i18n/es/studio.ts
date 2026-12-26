// The sine wheel (screens/lesson/studio/Stage.svelte): its controls, and the pick it sends to the chat.
import type english from '../en/studio'
import type { Translated } from '../types'

export default {
  // Picks (suggested replies, sent as the learner's words)
  'lesson.studio.pick.here': '¿Y aquí?',

  // The wheel
  'lesson.studio.stage.wheel': 'Rueda',
  'lesson.studio.stage.circle': 'Círculo unitario',
  'lesson.studio.stage.reading': 'sin {angle}°',
  'lesson.studio.stage.cos': 'cos {angle}° {rel} {value}',
  'lesson.studio.stage.radius': 'Radio = 1',
  'lesson.studio.stage.label': 'Ángulo de {angle} grados, altura {value}. Arrastra el punto o usa el control deslizante.',
  'lesson.studio.stage.expand': 'Ampliar laboratorio',
  'lesson.studio.stage.lab': 'Laboratorio del seno',
  'lesson.studio.stage.collapse': 'Cerrar laboratorio',
  'lesson.studio.stage.pause': 'Pausa',
  'lesson.studio.stage.playPair': 'Ver comparación',
  'lesson.studio.stage.playTurn': 'Ver una vuelta',
  'lesson.studio.stage.rewind': 'Volver al inicio',
  'lesson.studio.stage.slider': 'Ángulo en grados',
  'lesson.studio.stage.number': 'Fijar ángulo',
  'lesson.studio.stage.explain': 'Explicar {angle}° en el chat',
} satisfies Translated<typeof english>

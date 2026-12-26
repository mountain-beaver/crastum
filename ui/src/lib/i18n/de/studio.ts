// The sine wheel (screens/lesson/studio/Stage.svelte): its controls, and the pick it sends to the chat.
import type english from '../en/studio'
import type { Translated } from '../types'

export default {
  // Picks (suggested replies, sent as the learner's words)
  'lesson.studio.pick.here': 'Und hier?',

  // The wheel
  'lesson.studio.stage.wheel': 'Rad',
  'lesson.studio.stage.circle': 'Einheitskreis',
  'lesson.studio.stage.reading': 'sin {angle}°',
  'lesson.studio.stage.cos': 'cos {angle}° {rel} {value}',
  'lesson.studio.stage.radius': 'Radius = 1',
  'lesson.studio.stage.label': 'Winkel {angle} Grad, Höhe {value}. Ziehe den Punkt oder nutze den Schieberegler.',
  'lesson.studio.stage.expand': 'Labor vergrößern',
  'lesson.studio.stage.lab': 'Sinus-Labor',
  'lesson.studio.stage.collapse': 'Labor schließen',
  'lesson.studio.stage.pause': 'Pause',
  'lesson.studio.stage.playPair': 'Vergleich abspielen',
  'lesson.studio.stage.playTurn': 'Eine Umdrehung',
  'lesson.studio.stage.rewind': 'Zurück zum Start',
  'lesson.studio.stage.slider': 'Winkel in Grad',
  'lesson.studio.stage.number': 'Winkel einstellen',
  'lesson.studio.stage.explain': '{angle}° im Chat erklären',
} as const satisfies Translated<typeof english>

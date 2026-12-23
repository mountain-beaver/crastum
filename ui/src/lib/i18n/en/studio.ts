// The sine wheel (screens/lesson/studio/Stage.svelte): its controls, and the pick it sends to the chat.
export default {
  // Picks (suggested replies, sent as the learner's words)
  'lesson.studio.pick.here': 'What about here?',

  // The wheel
  'lesson.studio.stage.wheel': 'Wheel',
  'lesson.studio.stage.circle': 'Unit circle',
  'lesson.studio.stage.reading': 'sin {angle}°',
  'lesson.studio.stage.cos': 'cos {angle}° {rel} {value}',
  'lesson.studio.stage.radius': 'Radius = 1',
  'lesson.studio.stage.label': 'Angle {angle} degrees, height {value}. Drag the point or use the slider.',
  'lesson.studio.stage.expand': 'Expand lab',
  'lesson.studio.stage.lab': 'Sine lab',
  'lesson.studio.stage.collapse': 'Close lab',
  'lesson.studio.stage.pause': 'Pause',
  'lesson.studio.stage.playPair': 'Play comparison',
  'lesson.studio.stage.playTurn': 'Play one turn',
  'lesson.studio.stage.rewind': 'Return to start',
  'lesson.studio.stage.slider': 'Angle in degrees',
  'lesson.studio.stage.number': 'Set angle',
  'lesson.studio.stage.explain': 'Explain {angle}° in the chat',
} as const

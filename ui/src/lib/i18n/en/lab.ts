// Lab screen. Owned by the lab screen agent.
export default {
  'lab.title': 'Models',
  'lab.tabs': 'Models',
  'lab.tab.sine': 'Sine',
  'lab.tab.parabola': 'Parabola',
  'lab.tab.slope': 'Slope',
  'lab.tab.harmonic': 'Oscillation',
  'lab.tab.ohm': 'Ohm’s law',
  'lab.tab.binary-search': 'Binary search',
  'lab.tab.powers-of-two': 'Powers of two',
  'lab.tab.solids': '3D solids',
  'lab.openTopic': 'Open topic',

  // Solids: model and controls
  'lab.solid.label': 'Solid',
  'lab.solid.cylinder': 'Cylinder',
  'lab.solid.cone': 'Cone',
  'lab.reset': 'Reset',
  'lab.reset.done': 'Model reset to its starting values.',
  'lab.stage.role': '3D model',
  'lab.stage.label': 'Rotatable 3D model of a {solid}',
  'lab.stage.hint': 'Drag, swipe or use arrow keys to rotate',
  'lab.stage.summary':
    'Radius {radius} cm, height {height} cm, slice at {slice} percent of the height with radius {sliceRadius} cm.',
  'lab.stage.radius': 'r = {value} cm',
  'lab.radius': 'Radius',
  'lab.height': 'Height',
  'lab.slice': 'Slice height',
  'lab.value.cm': '{value} cm',
  'lab.value.percent': '{value} %',

  // Solids: result strip and data table
  'lab.result.label': 'Result',
  'lab.result.volume': 'Volume',
  'lab.result.area': 'Slice area',
  'lab.result.cm3': '{value} cm³',
  'lab.result.cm2': '{value} cm²',
  'lab.result.announce':
    '{solid}. Volume {volume} cubic centimetres. Slice area {area} square centimetres at {slice} percent of the height, slice radius {sliceRadius} centimetres.',
  'lab.table.open': 'Open data table',
  'lab.table.button': 'Table',
  'lab.table.title': 'Data table',
  'lab.table.caption': '{solid} · radius {radius} cm · height {height} cm · volume {volume} cm³',
  'lab.table.slice': 'Slice %',
  'lab.table.height': 'Height cm',
  'lab.table.radius': 'Radius cm',
  'lab.table.area': 'Area cm²',
  'lab.table.current': '{slice} · current',

  // Solids: prediction
  'lab.predict.heading': 'Test your prediction',
  'lab.predict.choices': 'Your prediction',
  'lab.predict.correct':
    'Correct. With r = {radius} cm and h = {height} cm the cylinder holds {cylinder} cm³ and the cone holds {cone} cm³.',
  'lab.predict.stale': 'The numbers changed. Choose an answer again to compare.',
  'lab.predict.loading': 'Loading the question',
  'lab.predict.missing': 'The question is not in the lab pack.',
  'lab.predict.checking': 'Checking your answer',
  'lab.thread': 'Solids lab',
  'lab.predict.wrong':
    'Not quite. Compare the volumes: with r = {radius} cm and h = {height} cm the cylinder holds {cylinder} cm³ and the cone holds {cone} cm³.',
} as const

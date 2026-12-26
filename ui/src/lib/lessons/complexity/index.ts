import { defineLesson } from '../types'
import Model from './Model.svelte'
import { ComplexityModel } from './model.svelte'
import en from './text.en'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'row', tasks: ['count-scan'] },
    { id: 'pairs', tasks: ['pairs-time', 'handshakes'] },
    { id: 'halve', tasks: ['halve-growth'] },
    { id: 'fade', tasks: ['faster-machine'] },
    { id: 'sort', tasks: ['merge-steps', 'test-misleads'] },
  ],
  text: { en, ru },
  createModel: () => new ComplexityModel(),
  view: Model,
})

import { defineLesson } from '../types'
import en from './text.en'
import Model from './Model.svelte'
import { IntegralModel } from './model.svelte'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'strips', tasks: ['readings', 'under-or-over'] },
    { id: 'signed', tasks: ['lift'] },
    { id: 'running', tasks: ['area-shape', 'speed-from-area'] },
    { id: 'anti', tasks: ['by-antiderivative'] },
  ],
  text: { en, ru },
  createModel: () => new IntegralModel(),
  view: Model,
})

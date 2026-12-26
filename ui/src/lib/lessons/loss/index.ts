import { defineLesson } from '../types'
import Model from './Model.svelte'
import { LossModel } from './model.svelte'
import en from './text.en'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'square', tasks: ['sum', 'mean'] },
    { id: 'length', tasks: ['median'] },
    { id: 'wild', tasks: ['shift', 'choose'] },
    { id: 'knob', tasks: ['bottom'] },
  ],
  text: { en, ru },
  createModel: () => new LossModel(),
  view: Model,
})

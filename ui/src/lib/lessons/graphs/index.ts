import { defineLesson } from '../types'
import Model from './Model.svelte'
import { GraphModel } from './model.svelte'
import en from './text.en'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'shape', tasks: ['count-cables'] },
    { id: 'odd', tasks: ['walk-possible', 'fix-walk'] },
    { id: 'rings', tasks: ['fewest-steps'] },
    { id: 'order', tasks: ['visit-order', 'never-stops'] },
    { id: 'length', tasks: ['quickest-way'] },
  ],
  text: { en, ru },
  createModel: () => new GraphModel(),
  view: Model,
})

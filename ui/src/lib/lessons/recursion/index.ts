import { defineLesson } from '../types'
import Model from './Model.svelte'
import { RecursionModel } from './model.svelte'
import en from './text.en'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'tower', tasks: ['tower-blocks'] },
    { id: 'folders', tasks: ['team'] },
    { id: 'stop', tasks: ['never-stops'] },
    { id: 'back', tasks: ['output-order', 'return-value'] },
    { id: 'memo', tasks: ['count-calls', 'remember'] },
  ],
  text: { en, ru },
  createModel: () => new RecursionModel(),
  view: Model,
})

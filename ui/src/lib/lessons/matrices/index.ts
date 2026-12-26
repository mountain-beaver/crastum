import { defineLesson } from '../types'
import en from './text.en'
import Model from './Model.svelte'
import { MatrixModel } from './model.svelte'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'columns', tasks: ['read-columns', 'mirror'] },
    { id: 'mix', tasks: ['apply'] },
    { id: 'order', tasks: ['two-moves'] },
    { id: 'area', tasks: ['pond', 'flatten', 'same-place'] },
  ],
  text: { en, ru },
  createModel: () => new MatrixModel(),
  view: Model,
})

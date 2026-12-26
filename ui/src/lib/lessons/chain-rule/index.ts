import { defineLesson } from '../types'
import en from './text.en'
import Model from './Model.svelte'
import { ChainModel } from './model.svelte'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'rates', tasks: ['two-rates'] },
    { id: 'place', tasks: ['square-inside', 'right-place', 'find-slip'] },
    { id: 'longer', tasks: ['gear-train'] },
    { id: 'layers', tasks: ['shrinking'] },
  ],
  text: { en, ru },
  createModel: () => new ChainModel(),
  view: Model,
})

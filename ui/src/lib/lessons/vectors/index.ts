import { defineLesson } from '../types'
import en from './text.en'
import Model from './Model.svelte'
import { VectorModel } from './model.svelte'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'step', tasks: ['same-flight'] },
    { id: 'sum', tasks: ['two-tugs', 'straight-across'] },
    { id: 'scale', tasks: ['how-many'] },
    { id: 'along', tasks: ['wrong-line', 'right-angle', 'taste'] },
  ],
  text: { en, ru },
  createModel: () => new VectorModel(),
  view: Model,
})

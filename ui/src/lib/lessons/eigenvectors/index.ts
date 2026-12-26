import { defineLesson } from '../types'
import en from './text.en'
import Model from './Model.svelte'
import { EigenModel } from './model.svelte'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'find', tasks: ['spot', 'factor'] },
    { id: 'compute', tasks: ['larger', 'arrow-for'] },
    { id: 'repeat', tasks: ['grow', 'two-towns'] },
    { id: 'turn', tasks: ['no-line'] },
  ],
  text: { en, ru },
  createModel: () => new EigenModel(),
  view: Model,
})

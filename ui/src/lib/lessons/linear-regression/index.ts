import { defineLesson } from '../types'
import Model from './Model.svelte'
import { LineModel } from './model.svelte'
import en from './text.en'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'lay', tasks: ['sum', 'slip'] },
    { id: 'knobs', tasks: ['meaning', 'zero'] },
    { id: 'best', tasks: ['pull'] },
    { id: 'beyond', tasks: ['beyond'] },
  ],
  text: { en, ru },
  createModel: () => new LineModel(),
  view: Model,
})

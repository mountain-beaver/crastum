import { defineLesson } from '../types'
import en from './text.en'
import Model from './Model.svelte'
import { ExponentialModel } from './model.svelte'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'race', tasks: ['before-full', 'outrun', 'town'] },
    { id: 'log', tasks: ['how-many', 'more-times'] },
    { id: 'ruler', tasks: ['scale'] },
    { id: 'base', tasks: ['a-moment-later'] },
  ],
  text: { en, ru },
  createModel: () => new ExponentialModel(),
  view: Model,
})

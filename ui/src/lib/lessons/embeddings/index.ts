import { defineLesson } from '../types'
import en from './text.en'
import Model from './Model.svelte'
import { MapModel } from './model.svelte'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'company', tasks: ['why-near', 'new-word'] },
    { id: 'angle', tasks: ['cosine', 'wrong-line', 'ten-times'] },
    { id: 'steps', tasks: ['same-step'] },
    { id: 'texts', tasks: ['which-texts'] },
  ],
  text: { en, ru },
  createModel: () => new MapModel(),
  view: Model,
})

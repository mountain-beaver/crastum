import { defineLesson } from '../types'
import en from './text.en'
import Model from './Model.svelte'
import { ChanceModel } from './model.svelte'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'share', tasks: ['estimate'] },
    { id: 'drown', tasks: ['payback', 'diluted'] },
    { id: 'grid', tasks: ['pairs'] },
    { id: 'area', tasks: ['both', 'independent'] },
    { id: 'atleast', tasks: ['at-least'] },
  ],
  text: { en, ru },
  createModel: () => new ChanceModel(),
  view: Model,
})

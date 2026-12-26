import { defineLesson } from '../types'
import en from './text.en'
import Model from './Model.svelte'
import { BayesModel } from './model.svelte'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'crowd', tasks: ['flagged'] },
    { id: 'formula', tasks: ['rates', 'two-towns'] },
    { id: 'again', tasks: ['second', 'same-error'] },
    { id: 'reverse', tasks: ['claim', 'turn-round'] },
  ],
  text: { en, ru },
  createModel: () => new BayesModel(),
  view: Model,
})

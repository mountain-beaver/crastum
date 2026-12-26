import { defineLesson } from '../types'
import Model from './Model.svelte'
import { AttentionModel } from './model.svelte'
import en from './text.en'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'look', tasks: ['bank'] },
    { id: 'ask', tasks: ['mix'] },
    { id: 'score', tasks: ['longer', 'wrong-line'] },
    { id: 'later', tasks: ['count', 'why-mask'] },
    { id: 'heads', tasks: ['heat-map'] },
  ],
  text: { en, ru },
  createModel: () => new AttentionModel(),
  view: Model,
})

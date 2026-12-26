import { defineLesson } from '../types'
import Model from './Model.svelte'
import { TransformerModel } from './model.svelte'
import en from './text.en'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'loop', tasks: ['runs', 'picks', 'written'] },
    { id: 'order', tasks: ['same-numbers'] },
    { id: 'add', tasks: ['two-layers'] },
    { id: 'grow', tasks: ['many-pairs'] },
    { id: 'likely', tasks: ['fluent'] },
  ],
  text: { en, ru },
  createModel: () => new TransformerModel(),
  view: Model,
})

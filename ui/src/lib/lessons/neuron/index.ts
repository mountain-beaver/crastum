import { defineLesson } from '../types'
import Model from './Model.svelte'
import { NeuronModel } from './model.svelte'
import en from './text.en'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'sum', tasks: ['weighted-sum', 'which-input'] },
    { id: 'turn', tasks: ['threshold', 'all-times'] },
    { id: 'bend', tasks: ['collapse'] },
    { id: 'three', tasks: ['impossible', 'between'] },
  ],
  text: { en, ru },
  createModel: () => new NeuronModel(),
  view: Model,
})

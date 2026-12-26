import { defineLesson } from '../types'
import Model from './Model.svelte'
import { HashModel } from './model.svelte'
import en from './text.en'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'place', tasks: ['which-cell'] },
    { id: 'collide', tasks: ['join-chain', 'meet-early'] },
    { id: 'grow', tasks: ['average-looks', 'wrong-move'] },
    { id: 'rule', tasks: ['same-number'] },
  ],
  text: { en, ru },
  createModel: () => new HashModel(),
  view: Model,
})

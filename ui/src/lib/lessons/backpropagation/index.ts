import { defineLesson } from '../types'
import Model from './Model.svelte'
import { BackModel } from './model.svelte'
import en from './text.en'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'nudge', tasks: ['extra-runs'] },
    { id: 'back', tasks: ['chain', 'weight-slope', 'wrong-line'] },
    { id: 'meet', tasks: ['fork'] },
    { id: 'closed', tasks: ['closed-bend'] },
    { id: 'vanish', tasks: ['long-chain'] },
  ],
  text: { en, ru },
  createModel: () => new BackModel(),
  view: Model,
})

import { defineLesson } from '../types'
import en from './text.en'
import Model from './Model.svelte'
import { SoftmaxModel } from './model.svelte'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'shares', tasks: ['two-words', 'wrong-line'] },
    { id: 'difference', tasks: ['ratio', 'shift'] },
    { id: 'temperature', tasks: ['find-t', 'game'] },
    { id: 'draw', tasks: ['sure'] },
  ],
  text: { en, ru },
  createModel: () => new SoftmaxModel(),
  view: Model,
})

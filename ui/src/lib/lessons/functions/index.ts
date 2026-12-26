import { defineLesson } from '../types'
import en from './text.en'
import Model from './Model.svelte'
import { FunctionModel } from './model.svelte'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'record', tasks: ['value'] },
    { id: 'shift', tasks: ['peak', 'other-town'] },
    { id: 'single', tasks: ['not-function', 'first-wrong'] },
    { id: 'undo', tasks: ['undo-number', 'undo-rule'] },
  ],
  text: { en, ru },
  createModel: () => new FunctionModel(),
  view: Model,
})

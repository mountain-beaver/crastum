import { defineLesson } from '../types'
import Model from './Model.svelte'
import { CurveModel } from './model.svelte'
import en from './text.en'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'bend', tasks: ['degree'] },
    { id: 'new', tasks: ['memoriser'] },
    { id: 'curves', tasks: ['pick', 'diagnose'] },
    { id: 'more', tasks: ['cure'] },
    { id: 'peek', tasks: ['leak'] },
  ],
  text: { en, ru },
  createModel: () => new CurveModel(),
  view: Model,
})

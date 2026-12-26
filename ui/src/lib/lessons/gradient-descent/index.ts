import { defineLesson } from '../types'
import de from './text.de'
import en from './text.en'
import es from './text.es'
import ptBR from './text.pt-BR'
import Model from './Model.svelte'
import { DescentModel } from './model.svelte'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'rule', tasks: ['one-step'] },
    { id: 'size', tasks: ['step-size', 'one-jump'] },
    { id: 'map', tasks: ['two-knobs'] },
    { id: 'valleys', tasks: ['stuck', 'plateau'] },
  ],
  text: { en, ru, de, es, 'pt-BR': ptBR },
  createModel: () => new DescentModel(),
  view: Model,
})

import { defineLesson } from '../types'
import de from './text.de'
import en from './text.en'
import es from './text.es'
import ptBR from './text.pt-BR'
import Model from './Model.svelte'
import { SlopeModel } from './model.svelte'
import ru from './text.ru'

export default defineLesson({
  sections: [
    { id: 'secant', tasks: ['average'] },
    { id: 'zoom', tasks: ['simplify', 'zero-over-zero'] },
    { id: 'trace', tasks: ['slope-graph', 'nearby'] },
    { id: 'corner', tasks: ['corner'] },
  ],
  text: { en, ru, de, es, 'pt-BR': ptBR },
  createModel: () => new SlopeModel(),
  view: Model,
})

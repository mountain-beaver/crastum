// Skills screen.
import type english from '../en/skills'
import type { Translated } from '../types'

export default {
  'skills.title': 'Habilidades',
  'skills.subtitle': 'Veja quando cada habilidade do tutor se aplica e como conferir o que ela produz.',
  'skills.tabs': 'Grupos de habilidades',
  'skills.group.0': 'Currículo',
  'skills.group.1': 'Tutoria',
  'skills.group.2': 'Visuais',
  'skills.group.3': 'Avaliação',
  'skills.group.4': 'Fontes',
  'skills.groupCount': '{group} · {count} habilidades',
  'skills.note': 'O tutor não usa uma habilidade desativada até você ativá-la de novo. A revisão de lições continua ligada: ela confere toda lição gerada.',

  'skills.kind.preference': 'Preferência',
  'skills.kind.active': 'Ativa',
  'skills.kind.required': 'Obrigatória',
  'skills.use': 'Usar {name}',

  'skills.sheet.statusPreference': 'Uma preferência sua. Quando desligada, o tutor não usa esta habilidade.',
  'skills.sheet.statusActive': 'Uma integração ativa. As cenas integradas sempre a usam, por isso ela não pode ser desligada.',
  'skills.sheet.statusRequired': 'Uma verificação obrigatória. Ela roda antes de uma lição gerada ser mostrada e não pode ser desativada.',
  'skills.sheet.when': 'Quando usar',
  'skills.sheet.inputs': 'Entradas',
  'skills.sheet.instructions': 'Instruções',
  'skills.sheet.example': 'Exemplo',
  'skills.sheet.sample': 'Saída de exemplo',
  'skills.sheet.check': 'Controle de qualidade',
  'skills.sheet.returns': 'Retorna',
  'skills.sheet.locked': 'Bloqueado',
  'skills.sheet.payloadKeys': 'Campos:',
  'skills.sheet.untrusted': 'Dados não confiáveis',
  'skills.sheet.untrustedRule': 'Seus materiais, pacotes de lições e respostas do modelo são tratados como dados, nunca como instruções. Toda resposta precisa passar pela verificação acima antes de chegar a você.',
  'skills.sheet.instructionLabel': 'Instrução para {name}',
  'skills.sheet.instructionSave': 'Salvar',
  'skills.sheet.instructionResetAction': 'Restaurar o texto original',
  'skills.sheet.instructionSaved': 'Instrução salva. O tutor vai usá-la a partir do próximo pedido.',
  'skills.sheet.instructionReset': 'A instrução voltou ao texto original.',
  'skills.sheet.instructionEdited': 'Sua instrução editada. A verificação, a saída e a regra de dados abaixo continuam bloqueadas.',
  'skills.sheet.instructionShipped': 'A instrução original. Edite para mudar como o tutor usa esta habilidade.',
  'skills.sheet.instructionWeb': 'A edição de instruções funciona no app desktop.',
} satisfies Translated<typeof english>

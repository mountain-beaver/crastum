// Skills screen. Owned by the skills screen agent.
import type english from '../en/skills'
import type { Translated } from '../types'

export default {
  'skills.title': 'Habilidades',
  'skills.subtitle': 'Descubre cuándo se aplica cada habilidad del tutor y cómo comprobar lo que produce.',
  'skills.tabs': 'Grupos de habilidades',
  'skills.group.0': 'Plan de estudios',
  'skills.group.1': 'Tutoría',
  'skills.group.2': 'Visuales',
  'skills.group.3': 'Evaluación',
  'skills.group.4': 'Fuentes',
  'skills.groupCount': '{group} · {count} habilidades',
  'skills.note': 'El tutor no usa una habilidad desactivada hasta que la vuelves a activar. La revisión de lecciones sigue activa: comprueba cada lección generada.',

  'skills.kind.preference': 'Preferencia',
  'skills.kind.active': 'Activa',
  'skills.kind.required': 'Obligatoria',
  'skills.use': 'Usar {name}',

  'skills.sheet.statusPreference': 'Una preferencia que controlas tú. Cuando está desactivada, el tutor no usa esta habilidad.',
  'skills.sheet.statusActive': 'Una integración activa. Las escenas integradas la usan siempre, así que no tiene interruptor.',
  'skills.sheet.statusRequired': 'Una comprobación obligatoria. Se ejecuta antes de mostrar una lección generada y no se puede desactivar.',
  'skills.sheet.when': 'Cuándo usarla',
  'skills.sheet.inputs': 'Entradas',
  'skills.sheet.instructions': 'Instrucciones',
  'skills.sheet.example': 'Ejemplo',
  'skills.sheet.sample': 'Salida de ejemplo',
  'skills.sheet.check': 'Control de calidad',
  'skills.sheet.returns': 'Devuelve',
  'skills.sheet.locked': 'Bloqueado',
  'skills.sheet.payloadKeys': 'Campos:',
  'skills.sheet.untrusted': 'Datos no fiables',
  'skills.sheet.untrustedRule': 'Tus materiales, los paquetes de lecciones y las respuestas del modelo se tratan como datos, nunca como instrucciones. Toda respuesta debe superar el control anterior antes de que la veas.',
  'skills.sheet.instructionLabel': 'Instrucción de {name}',
  'skills.sheet.instructionSave': 'Guardar',
  'skills.sheet.instructionResetAction': 'Restablecer el texto original',
  'skills.sheet.instructionSaved': 'Instrucción guardada. El tutor la usa desde la próxima solicitud.',
  'skills.sheet.instructionReset': 'Instrucción restablecida al texto original.',
  'skills.sheet.instructionEdited': 'Tu instrucción editada. El control, la salida y la regla de datos de abajo siguen bloqueados.',
  'skills.sheet.instructionShipped': 'La instrucción original. Edítala para cambiar cómo usa el tutor esta habilidad.',
  'skills.sheet.instructionWeb': 'La edición de instrucciones funciona en la app de escritorio.',
} satisfies Translated<typeof english>

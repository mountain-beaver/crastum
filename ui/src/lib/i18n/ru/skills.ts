// Skills screen.
import type english from '../en/skills'
import type { Russian } from '../types'

export default {
  'skills.title': 'Навыки',
  'skills.subtitle': 'Посмотрите, когда применяется каждый навык тьютора и как проверить, что он выдаёт.',
  'skills.tabs': 'Группы навыков',
  'skills.group.0': 'Программа',
  'skills.group.1': 'Обучение',
  'skills.group.2': 'Наглядность',
  'skills.group.3': 'Оценивание',
  'skills.group.4': 'Источники',
  'skills.groupCount': '{group} · навыков: {count}',
  'skills.note': 'Выключенный навык тьютор не использует, пока вы снова его не включите. Проверка уроков остаётся включённой: она проверяет каждый созданный урок.',

  'skills.kind.preference': 'По желанию',
  'skills.kind.active': 'Активный',
  'skills.kind.required': 'Обязательный',
  'skills.use': 'Использовать: {name}',

  'skills.sheet.statusPreference': 'Это решаете вы. Когда навык выключен, тьютор его не использует.',
  'skills.sheet.statusActive': 'Действующая интеграция. Встроенные модели всегда её используют, поэтому переключателя нет.',
  'skills.sheet.statusRequired': 'Обязательная проверка. Она выполняется до того, как созданный урок будет показан, и выключить её нельзя.',
  'skills.sheet.when': 'Когда применяется',
  'skills.sheet.inputs': 'Входные данные',
  'skills.sheet.instructions': 'Инструкции',
  'skills.sheet.example': 'Пример',
  'skills.sheet.sample': 'Пример результата',
  'skills.sheet.check': 'Проверка качества',
  'skills.sheet.returns': 'Что возвращает',
  'skills.sheet.locked': 'Не меняется',
  'skills.sheet.payloadKeys': 'Поля:',
  'skills.sheet.untrusted': 'Недоверенные данные',
  'skills.sheet.untrustedRule': 'Ваши материалы, наборы уроков и ответы моделей считаются данными и никогда инструкциями. Каждый ответ должен пройти проверку выше, прежде чем вы его увидите.',
  'skills.sheet.instructionLabel': 'Инструкция для навыка «{name}»',
  'skills.sheet.instructionSave': 'Сохранить',
  'skills.sheet.instructionResetAction': 'Вернуть исходный текст',
  'skills.sheet.instructionSaved': 'Инструкция сохранена. Тьютор применит её со следующего запроса.',
  'skills.sheet.instructionReset': 'Исходный текст инструкции восстановлен.',
  'skills.sheet.instructionEdited': 'Ваша изменённая инструкция. Проверка, результат и правило о данных ниже не меняются.',
  'skills.sheet.instructionShipped': 'Исходная инструкция. Измените её, чтобы тьютор применял этот навык иначе.',
  'skills.sheet.instructionWeb': 'Менять инструкции можно в настольном приложении.',
} satisfies Russian<typeof english>

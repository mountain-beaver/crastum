// Library screen.
import type english from '../en/library'
import type { Russian } from '../types'

export default {
  'library.title': 'Библиотека',
  'library.subtitle': 'Встроенные уроки, загруженные тексты и ваши заметки.',
  'library.tabs': 'Виды библиотеки',
  'library.tab.sources': 'Источники',
  'library.tab.notes': 'Заметки',
  'library.tab.imported': 'Загруженное',
  'library.import': 'Загрузить текст',
  'library.importPdf': 'Загрузить PDF',
  'library.pdfWeb': 'PDF можно загрузить в настольном приложении. Здесь загружаются файлы TXT и MD.',
  'library.preview.pdf': 'PDF · {pages} · {size} · только текст, без изображений',
  'library.preview.pages.one': '{count} страница',
  'library.preview.pages.few': '{count} страницы',
  'library.preview.pages.many': '{count} страниц',
  'library.preview.pages.other': '{count} страницы',
  'library.preview.pdfTruncated': 'В PDF больше текста, чем хранит библиотека: загружена только первая часть.',
  'library.import.fileLabel': 'Файл TXT или MD для загрузки',

  'library.notes.empty.title': 'Заметок пока нет',
  'library.notes.empty.line': 'Здесь по темам собраны заметки, которые вы пишете в уроках.',
  'library.notes.empty.action': 'Написать заметку в уроке',

  'library.imported.empty.title': 'Пока ничего не загружено',
  'library.imported.empty.line': 'Добавьте файл TXT или MD до 256 КиБ. Он останется на этом устройстве.',
  'library.imported.empty.action': 'Выбрать файл',
  'library.imported.fact': 'Знаков: {characters} · добавлено: {when}',
  'library.imported.privacy': 'Загруженный текст лежит на этом устройстве обычным текстом. Без вашего согласия он никогда не отправляется модели.',

  'library.preview.attachTitle': 'Добавить {name}?',
  'library.preview.attachLine': 'Предпросмотр файла. Пока вы его не добавите, ничего не сохраняется.',
  'library.preview.attach': 'Добавить в библиотеку',
  'library.preview.stats': 'Знаков: {characters} · строк: {lines}',
  'library.preview.truncated': 'Показаны первые знаки: {shown}.',
  'library.preview.remove': 'Убрать из библиотеки',
  'library.preview.added': 'Добавлено: {when}',

  'library.error.type': '{name}: это не файл TXT или MD. Выберите файл с расширением .txt или .md.',
  'library.error.size': '{name}: файл больше 256 КиБ. Выберите файл поменьше.',
  'library.error.unreadable': 'Не удалось прочитать {name}. Файл пуст или это не текст в UTF-8.',
  'library.error.duplicate': 'Такой текст уже есть в библиотеке. Ничего не добавлено.',
  'library.error.full': 'Библиотека вмещает до 50 загруженных файлов. Уберите один, чтобы добавить другой.',
  'library.status.attachedUnsaved': '{name}: добавлено только на этот сеанс. Сохранить не удалось.',
  'library.status.attached': '{name}: добавлено в вашу библиотеку.',
  'library.status.removed': '{name}: убрано из вашей библиотеки.',
} satisfies Russian<typeof english>

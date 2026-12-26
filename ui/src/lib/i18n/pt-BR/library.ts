// Library screen.
import type english from '../en/library'
import type { Translated } from '../types'

export default {
  'library.title': 'Biblioteca',
  'library.subtitle': 'Lições integradas, textos importados e suas notas.',
  'library.tabs': 'Seções da biblioteca',
  'library.tab.sources': 'Fontes',
  'library.tab.notes': 'Notas',
  'library.tab.imported': 'Importados',
  'library.import': 'Importar texto',
  'library.importPdf': 'Importar PDF',
  'library.pdfWeb': 'A importação de PDF funciona no app desktop. Aqui você pode importar arquivos TXT e MD.',
  'library.preview.pdf': 'PDF · {pages} · {size} · só texto, sem imagens',
  'library.preview.pages.one': '{count} página',
  'library.preview.pages.other': '{count} páginas',
  'library.preview.pdfTruncated': 'O PDF tem mais texto do que a biblioteca guarda: só a primeira parte foi importada.',
  'library.import.fileLabel': 'Arquivo TXT ou MD para importar',

  'library.notes.empty.title': 'Nenhuma nota ainda',
  'library.notes.empty.line': 'As notas que você escreve nas lições são reunidas aqui por tópico.',
  'library.notes.empty.action': 'Escrever uma nota na lição',

  'library.imported.empty.title': 'Nada importado ainda',
  'library.imported.empty.line': 'Anexe um arquivo TXT ou MD de até 256 KiB. Ele fica neste dispositivo.',
  'library.imported.empty.action': 'Escolher arquivo',
  'library.imported.fact': '{characters} caracteres · adicionado {when}',
  'library.imported.privacy': 'O texto importado fica em texto simples neste dispositivo. Ele nunca é enviado a um modelo sem o seu consentimento.',

  'library.preview.attachTitle': 'Anexar {name}?',
  'library.preview.attachLine': 'Prévia do arquivo. Nada é salvo até você anexar.',
  'library.preview.attach': 'Anexar à biblioteca',
  'library.preview.stats': '{characters} caracteres · {lines} linhas',
  'library.preview.truncated': 'Mostrando os primeiros {shown} caracteres.',
  'library.preview.remove': 'Remover da biblioteca',
  'library.preview.added': 'Adicionado {when}.',

  'library.error.type': '{name} não é um arquivo TXT nem MD. Escolha um arquivo que termine em .txt ou .md.',
  'library.error.size': '{name} tem mais de 256 KiB. Escolha um arquivo menor.',
  'library.error.unreadable': 'Não foi possível ler {name}. O arquivo está vazio ou não é um texto UTF-8.',
  'library.error.duplicate': 'Esse texto já está na sua biblioteca. Nada foi adicionado.',
  'library.error.full': 'A biblioteca comporta até 50 arquivos importados. Remova um para adicionar outro.',
  'library.status.attachedUnsaved': '{name} está anexado só nesta visita. Não foi possível salvar.',
  'library.status.attached': '{name} foi anexado à sua biblioteca.',
  'library.status.removed': '{name} foi removido da sua biblioteca.',
} satisfies Translated<typeof english>

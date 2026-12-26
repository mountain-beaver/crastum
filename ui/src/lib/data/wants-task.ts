// "Give me a task" in plain words, in Russian, English or German: the app then prepares a
// checked task and the tutor only explains. A request for help with a task one already has
// ("help me solve this problem", "a hint for the task") is not one.

const RU =
  /(?:^|[^а-яё])(?:дай|дайте|придумай|составь|подкинь|хочу|нужна|нужно|ещ[её])(?:\s+(?!(?:к|с|со|для|о|об|по|в|про|как|раз|понять|решить|решать|подсказк\S*|ответ\S*|решени\S*|объясн\S*|помощ\S*|помоч\S*|разбор\S*|разобрать\S*|провер\S*|покажи)(?!\p{L}))[^\s.?!]+){0,4}\s+(?:задач|задани|упражнен)/iu

const EN =
  /\b(?:give|want|make|create|another|more)(?:\s+(?!(?:to|for|about|with|in|on|of|hint|hints|answer|solution|help|explanation|details)\b)[^\s.?!]+){0,4}\s+(?:exercises?|tasks?|problems?)\b/i

// After a verb, an article of "a new one" may stand before the noun, never "the/this/my one".
const DE_STOP =
  'der|die|das|den|dem|des|dies\\p{L}*|mein\\p{L}*|bei|zu|zur|zum|mit|für|über|an|tipp|hinweis|lösung|erklärung|hilfe|antwort'
const DE = new RegExp(
  `(?<!\\p{L})(?:(?:gib|gibst|gebt|geben|stell|stelle|stellst|erstell|erstelle|mach|mache|machst|will|möchte|hätte|brauche)(?:\\s+(?!(?:${DE_STOP})(?!\\p{L}))[^\\s.?!,]+){0,4}|(?:noch|mehr)(?:\\s+(?:eine|ein|einen|paar|weitere|neue)){0,2}|(?:eine|noch)\\s+(?:neue|weitere))\\s+(?:\\p{L}+-)?(?:aufgaben?|übung(?:en)?|uebung(?:en)?)(?!\\p{L})`,
  'iu',
)

// A request taken back: "не дай мне задачу", "don't give me a task". The negation stands right
// before the words that ask (only small words may come between), or, in German, inside them
// ("gib mir keine Aufgabe"). One after a comma ("задачу, не слишком сложную") changes nothing.
const NEGATION = "(?:не|нет|без|don['’]?t|do not|not|no|never|stop|nicht|kein\\p{L}*)"
const FILLER = '(?:надо|нужно|нужна|мне|больше|пока|сейчас|я|to|me|please|do|i|want|need|ich|bitte|mir|will|möchte)'
const NEGATED_BEFORE = new RegExp(`(?<!\\p{L})(?<!why )${NEGATION}(?:\\s+${FILLER})*\\s*$`, 'iu')
const NEGATED_INSIDE = /(?<!\p{L})kein\p{L}*(?!\p{L})/iu

export function wantsTask(text: string): boolean {
  return [RU, EN, DE].some((rule) =>
    [...text.matchAll(new RegExp(rule.source, `${rule.flags}g`))].some((m) => {
      // A rule's match may begin with the character before its first word.
      const start = m.index + (m[0].length - m[0].replace(/^[^\p{L}]+/u, '').length)
      const clause = text.slice(0, start).split(/[.,;:!?\n]/).at(-1) ?? ''
      return !NEGATED_BEFORE.test(clause) && !NEGATED_INSIDE.test(m[0])
    }),
  )
}

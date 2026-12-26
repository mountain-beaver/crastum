// Words a built-in topic is looked for by in Ctrl+K, written by hand (D-121): Russian, English
// and German, whatever the interface language.
export const SEARCH_WORDS: Readonly<Record<string, readonly string[]>> = {
  sine: ['синус', 'единичная окружность', 'тригонометрия', 'угол', 'sine', 'unit circle', 'trigonometry', 'angle', 'Sinus', 'Einheitskreis', 'Winkel'],
  parabola: ['парабола', 'квадратичная функция', 'сдвиг графика', 'вершина', 'parabola', 'quadratic function', 'vertex', 'Parabel', 'quadratische Funktion', 'Scheitelpunkt'],
  slope: ['наклон прямой', 'наклон кривой', 'крутизна', 'угловой коэффициент', 'производная', 'slope', 'gradient', 'steepness', 'derivative', 'Steigung', 'Gefälle', 'Ableitung'],
  harmonic: ['гармонические колебания', 'маятник', 'пружина', 'период', 'частота', 'harmonic motion', 'oscillation', 'pendulum', 'spring', 'Schwingung', 'Pendel', 'Feder'],
  ohm: ['закон Ома', 'ток', 'напряжение', 'сопротивление', 'электричество', "Ohm's law", 'current', 'voltage', 'resistance', 'ohmsches Gesetz', 'Strom', 'Spannung', 'Widerstand'],
  'binary-search': ['двоичный поиск', 'бинарный поиск', 'алгоритм', 'отсортированный массив', 'binary search', 'algorithm', 'sorted array', 'binäre Suche', 'Algorithmus'],
  'powers-of-two': ['степени двойки', 'двоичная система', 'биты', 'экспонента', 'powers of two', 'binary', 'bits', 'exponent', 'Zweierpotenzen', 'Dualsystem', 'Exponent'],
}

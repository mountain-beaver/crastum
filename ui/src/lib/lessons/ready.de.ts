// The German texts of the seven packs that came before the lesson series: every version of every task.
// Read by translate.ts, loaded only in the German interface.
import type { PackText, VersionText } from './types'

const task = (title: string, ...versions: VersionText[]) => ({ title, versions })

export const READY_DE: Readonly<Record<string, PackText>> = {
  'atlas.sine': {
    rev: 1,
    title: 'Sinus und Einheitskreis',
    tasks: {
      'highest-point': task('Finde den höchsten Punkt', {
        table: { caption: 'Höhe des Punktes auf dem Einheitskreis bei ausgewählten Winkeln', columns: ['Winkel (Grad)', 'Höhe (Sinus)'] },
        prompt: 'Ziehe den Punkt auf dem Einheitskreis dorthin, wo er am höchsten über der waagerechten Achse liegt.',
        hint: 'Die Höhe des Punktes ist sein Sinus. Wo auf dem Kreis liegt der Punkt am höchsten?',
        repairs: { 'largest-angle-highest': 'Die Höhe hängt davon ab, wo der Punkt ist, nicht davon, wie groß der Winkel ist: Bei 360 Grad ist der Punkt wieder dort, wo er gestartet ist.' },
      }),
      'sine-30': task('Sinus bei 30 Grad ablesen', {
        table: { caption: 'Höhe des Punktes nach jeder Vierteldrehung', columns: ['Winkel (Grad)', 'Höhe (Sinus)'] },
        prompt: 'Der Punkt steht bei 30 Grad. Wie groß ist seine Höhe, sin 30°?',
        hint: 'Im rechtwinkligen Dreieck unter dem Punkt ist die Seite gegenüber dem Winkel von 30 Grad halb so lang wie der Radius.',
        repairs: { 'cosine-for-sine': 'Der Sinus ist die senkrechte Höhe des Punktes. Der waagerechte Abstand von der Mitte ist der Kosinus.' },
      }),
      'sign-210': task('Vorzeichen unter der Achse', {
        prompt: 'Bei 210 Grad liegt der Punkt unter der waagerechten Achse, auf der linken Seite. Welches Vorzeichen hat sin 210°?',
        hint: 'Der Sinus ist eine Höhe. Welches Vorzeichen hat eine Höhe unter der waagerechten Achse?',
        options: { pos: 'Positiv', neg: 'Negativ', zero: 'Null' },
        repairs: { 'quadrant-sign': 'Unter der waagerechten Achse ist jede Höhe negativ, egal auf welcher Seite des Kreises der Punkt liegt.' },
      }),
      'sine-210': task('Sinus von 210 Grad', {
        prompt: 'Wie groß ist sin 210°?',
        hint: '210 Grad sind 30 Grad nach der halben Drehung: Die Höhe hat den Betrag von sin 30° und das Vorzeichen der unteren Hälfte.',
        repairs: { 'quadrant-sign': 'Der Betrag stimmt, aber der Punkt liegt unter der waagerechten Achse, also ist seine Höhe negativ.' },
      }),
      'same-sine': task('Winkel mit gleicher Höhe', {
        prompt: 'Wähle alle Winkel, deren Sinus gleich sin 30° ist.',
        hint: 'Spiegle den Punkt bei 30 Grad an der senkrechten Achse und zähle volle Drehungen dazu.',
        repairs: { 'reflect-across-horizontal-axis': 'Spiegeln an der waagerechten Achse dreht das Vorzeichen der Höhe um. Spiegeln an der senkrechten Achse (180° minus Winkel) erhält es.' },
      }),
      'full-turn': task('Nach einer vollen Drehung', {
        prompt: 'Richtig oder falsch: sin 360° ist gleich sin 0°.',
        hint: 'Wo ist der Punkt nach einer vollen Drehung?',
        repairs: { 'largest-angle-highest': 'Nach einer vollen Drehung ist der Punkt wieder am Start, seine Höhe ist also dieselbe.' },
      }),
    },
  },
  'atlas.slope': {
    rev: 2,
    title: 'Steigung einer Geraden',
    tasks: {
      'rise-over-run': task('Steigung aus zwei Punkten', {
        // Only revision 1 has the table: a session begun with it still shows it.
        table: { caption: 'Zwei Punkte auf der Geraden', columns: ['x', 'y'] },
        prompt: 'Eine Gerade geht durch (1, 2) und (3, 6). Wie groß ist ihre Steigung?',
        hint: 'Die Steigung gibt an, wie stark sich y ändert, wenn x um eins wächst.',
        repairs: { 'run-over-rise': 'Die Steigung ist die Änderung von y geteilt durch die Änderung von x, nicht umgekehrt.' },
      }, { prompt: 'Eine Gerade geht durch (1, 3) und (3, 11). Wie groß ist ihre Steigung?', hint: 'Die Steigung gibt an, wie stark sich y ändert, wenn x um eins wächst.', repairs: { 'run-over-rise': 'Die Steigung ist die Änderung von y geteilt durch die Änderung von x, nicht umgekehrt.' } }, { prompt: 'Eine Gerade geht durch (2, 4) und (5, 19). Wie groß ist ihre Steigung?', hint: 'Die Steigung gibt an, wie stark sich y ändert, wenn x um eins wächst.', repairs: { 'run-over-rise': 'Die Steigung ist die Änderung von y geteilt durch die Änderung von x, nicht umgekehrt.' } }),
      'set-line': task('Stelle eine Gerade ein', {
        table: { caption: 'Punkte auf der Ausgangsgeraden y = 0', columns: ['x', 'y'] },
        prompt: 'Stelle die Gerade y = 2x + 1 ein.',
        hint: 'In y = mx + b ist m die Steigung und b gibt an, wo die Gerade die y-Achse schneidet.',
        repairs: { 'slope-intercept-swap': 'Die Zahl vor x ist die Steigung; die einzeln addierte Zahl ist der Schnittpunkt mit der y-Achse.' },
      }, { prompt: 'Stelle die Gerade y = −x + 2 ein.', hint: 'In y = mx + b ist m die Steigung und b gibt an, wo die Gerade die y-Achse schneidet.', repairs: { 'slope-intercept-swap': 'Die Zahl vor x ist die Steigung; die einzeln addierte Zahl ist der Schnittpunkt mit der y-Achse.' } }, { prompt: 'Stelle die Gerade y = 3x − 2 ein.', hint: 'In y = mx + b ist m die Steigung und b gibt an, wo die Gerade die y-Achse schneidet.', repairs: { 'slope-intercept-swap': 'Die Zahl vor x ist die Steigung; die einzeln addierte Zahl ist der Schnittpunkt mit der y-Achse.' } }),
      'fastest-rise': task('Steigungen vergleichen', {
        prompt: 'Welche Gerade steigt von links nach rechts am schnellsten?',
        hint: 'Vergleiche die Zahlen vor x, nicht die addierten Zahlen.',
        repairs: { 'intercept-as-slope': 'Die addierte Zahl verschiebt die Gerade nur nach oben oder unten; wie steil sie ist, bestimmt die Zahl vor x.' },
      }, { prompt: 'Drei Geraden: y = 4x − 2, y = x + 7, y = 2x + 3. Welche steigt von links nach rechts am schnellsten?', hint: 'Vergleiche die Zahlen vor x, nicht die addierten Zahlen.', repairs: { 'intercept-as-slope': 'Die addierte Zahl verschiebt die Gerade nur nach oben oder unten; wie steil sie ist, bestimmt die Zahl vor x.' } }, { prompt: 'Drei Geraden: y = x + 6, y = 0.5x + 9, y = 3x − 4. Welche steigt von links nach rechts am schnellsten?', hint: 'Vergleiche die Zahlen vor x, nicht die addierten Zahlen.', repairs: { 'intercept-as-slope': 'Die addierte Zahl verschiebt die Gerade nur nach oben oder unten; wie steil sie ist, bestimmt die Zahl vor x.' } }),
      horizontal: task('Eine waagerechte Gerade', {
        prompt: 'Richtig oder falsch: Die Gerade y = 4 hat die Steigung 0.',
        hint: 'Wie stark ändert sich y, wenn x um eins wächst?',
        repairs: { 'horizontal-undefined': 'Eine waagerechte Gerade steigt nie: null geteilt durch jede Änderung von x ergibt 0. Nicht definiert ist die Steigung bei einer senkrechten Geraden.' },
      }, { prompt: 'Richtig oder falsch: Die Gerade y = −2 hat die Steigung −2.', hint: 'Wie stark ändert sich y, wenn x um eins wächst?', repairs: { 'constant-as-slope': 'Eine waagerechte Gerade steigt nie: y ändert sich nicht, wenn x wächst.' } }, { prompt: 'Richtig oder falsch: Die Gerade y = 7 hat keine Steigung, weil sie nicht definiert ist.', hint: 'Wie stark ändert sich y, wenn x um eins wächst?', repairs: { 'horizontal-undefined': 'Eine waagerechte Gerade steigt nie: y ändert sich nicht, wenn x wächst.' } }),
      'write-line': task('Schreibe eine Gerade auf', {
        prompt: 'Schreibe die Gerade durch (0, 1) mit der Steigung 3 als Term in x.',
        hint: 'Beginne mit der Steigung mal x und addiere dann den y-Achsenabschnitt.',
        repairs: { 'slope-intercept-swap': 'Die Steigung wird mit x multipliziert; der Punkt (0, 1) liefert die einzeln addierte Zahl.' },
      }, { prompt: 'Schreibe die Gerade durch (0, −2) mit der Steigung 4 als Term in x.', hint: 'Beginne mit der Steigung mal x und addiere dann den y-Achsenabschnitt.', repairs: { 'slope-intercept-swap': 'Die Steigung wird mit x multipliziert; der Punkt (0, −2) liefert die einzeln addierte Zahl.' } }, { prompt: 'Schreibe die Gerade durch (0, 5) mit der Steigung −3 als Term in x.', hint: 'Beginne mit der Steigung mal x und addiere dann den y-Achsenabschnitt.', repairs: { 'slope-intercept-swap': 'Die Steigung wird mit x multipliziert; der Punkt (0, 5) liefert die einzeln addierte Zahl.' } }),
    },
  },
  'atlas.ohm': {
    rev: 1,
    title: 'Ohmsches Gesetz',
    tasks: {
      'set-current': task('Stromstärke einstellen', {
        table: { caption: 'Stromstärke durch den Widerstand von 4 Ω', columns: ['Spannung (V)', 'Stromstärke (A)'] },
        prompt: 'Der Widerstand hat 4 Ω. Stelle die Spannung so ein, dass ein Strom von 3 A fließt.',
        hint: 'Jedes Ampere durch 4 Ω braucht 4 Volt.',
        repairs: { 'current-equals-voltage': 'Spannung und Stromstärke sind verschiedene Größen: Die nötige Spannung ist Stromstärke mal Widerstand.' },
      }),
      current: task('Stromstärke berechnen', {
        prompt: 'An einem Widerstand von 4 Ω liegt eine Spannung von 12 V an. Welcher Strom fließt?',
        hint: 'Die Stromstärke ist Spannung geteilt durch Widerstand.',
        unit: 'A',
        repairs: { 'multiply-instead-of-divide': 'I = U / R: Teile die Spannung durch den Widerstand.' },
      }),
      resistance: task('Widerstand berechnen', {
        prompt: 'Eine Batterie mit 9 V treibt einen Strom von 0,5 A durch einen Widerstand. Wie groß ist der Widerstand?',
        hint: 'Stelle U = I · R nach R um.',
        unit: 'Ω',
        repairs: { 'multiply-instead-of-divide': 'R = U / I: Teile die Spannung durch die Stromstärke.' },
      }),
      'double-voltage': task('Spannung verdoppeln', {
        prompt: 'Der Widerstand bleibt gleich und die Spannung verdoppelt sich. Was passiert mit der Stromstärke?',
        hint: 'Bei festem Widerstand ist die Stromstärke proportional zur Spannung.',
        options: { doubles: 'Sie verdoppelt sich', halves: 'Sie halbiert sich', same: 'Sie bleibt gleich' },
        repairs: { 'inverse-proportion': 'Bei festem R wächst I = U / R im gleichen Verhältnis wie U.' },
      }),
      'ohm-expr': task('Schreibe das Gesetz auf', {
        prompt: 'Schreibe die Stromstärke I in Ampere als Term in der Spannung U für einen Widerstand von 4 Ω.',
        hint: 'Die Stromstärke ist Spannung geteilt durch Widerstand.',
        repairs: { 'multiply-instead-of-divide': 'Teile die Spannung durch den Widerstand, statt mit ihm zu multiplizieren.' },
      }),
    },
  },
  'atlas.binary-search': {
    rev: 2,
    title: 'Binäre Suche',
    tasks: {
      'halve-to-four': task('Halbieren bis vier Elemente', {
        table: { caption: 'Übrige Elemente nach dem Halbieren von 64 Elementen', columns: ['Halbierungen', 'übrig'] },
        prompt: 'Beginne mit 64 sortierten Elementen. Stelle die Zahl der Halbierungen ein, nach der 4 Elemente übrig sind.',
        hint: 'Jede Halbierung behält die Hälfte von dem, was übrig ist.',
        repairs: { 'off-by-one': 'Zähle die Schritte, nicht die Zahlen: Von 64 auf 32 ist der erste Schritt. Mach so weiter.' },
      }),
      'halvings-1024': task('Halbierungen bei 1024', {
        prompt: 'Wie oft musst du 1024 sortierte Elemente halbieren, bis nur noch eines übrig ist?',
        hint: 'Schreibe 1024 als Zweierpotenz.',
        repairs: { 'linear-thinking': 'Jeder Schritt verwirft die Hälfte des Rests: Zähle also die Halbierungen, nicht die entfernten Elemente. Zerlege 1024 in Zweien und zähle sie.' },
      }),
      'sorted-required': task('Was die binäre Suche braucht', {
        prompt: 'Richtig oder falsch: Die binäre Suche findet ein Element in einer unsortierten Liste.',
        hint: 'Woher weißt du, welche Hälfte du verwerfen kannst?',
        repairs: { 'sorted-precondition': 'Die halbe Liste zu verwerfen geht nur, wenn die Reihenfolge verrät, in welcher Hälfte das Gesuchte nicht sein kann.' },
      }),
      'next-half': task('Welche Hälfte als Nächstes', {
        prompt: 'Du suchst 37 in der sortierten Liste 3, 8, 15, 22, 37, 41, 56. Das mittlere Element ist 22. Wo suchst du weiter?',
        hint: 'Ist das Gesuchte größer oder kleiner als das mittlere Element?',
        options: { left: 'In der linken Hälfte', right: 'In der rechten Hälfte', restart: 'Wieder beim ersten Element' },
        repairs: { 'direction-of-search': 'Die Liste ist aufsteigend sortiert: Ein Gesuchtes, das größer als das mittlere Element ist, liegt rechts davon.' },
      }),
      'one-step': task('Ein Schritt in der richtigen Reihenfolge', {
        prompt: 'Bringe die Teile eines Schritts der binären Suche in die richtige Reihenfolge.',
        hint: 'Du kannst erst eine Hälfte verwerfen, wenn du weißt, wie sich das mittlere Element zum Gesuchten verhält.',
        options: { middle: 'Das mittlere Element nehmen', compare: 'Es mit dem Gesuchten vergleichen', discard: 'Die Hälfte verwerfen, in der das Gesuchte nicht sein kann', repeat: 'Mit der übrigen Hälfte wiederholen' },
        repairs: { 'discard-before-compare': 'Welche Hälfte man verwirft, weiß man erst, nachdem man das mittlere Element mit dem Gesuchten verglichen hat.' },
      }),
      'items-left-expr': task('Rest nach n Halbierungen', {
        prompt: 'Schreibe die Zahl der Elemente, die nach n Halbierungen von 64 Elementen übrig sind, als Term in n.',
        hint: 'Jede Halbierung teilt noch einmal durch 2.',
        repairs: { 'linear-thinking': 'Halbieren teilt den Rest jedes Mal durch 2; es zieht nicht immer denselben Betrag ab.' },
      }),
    },
  },
  'atlas.harmonic': {
    rev: 1,
    title: 'Harmonische Schwingung',
    tasks: {
      'centre-moving-down': task('Abwärts durch die Mitte', {
        table: { caption: 'Auslenkung als Bruchteil der Amplitude über eine Periode', columns: ['Phase (Grad)', 'Auslenkung / Amplitude'] },
        prompt: 'Die Auslenkung der Masse ist die Amplitude mal der Sinus der Phase. Stelle die Phase ein, bei der die Masse abwärts durch die Mitte geht.',
        hint: 'In der Mitte ist die Auslenkung null. Wird sie gleich wachsen oder abnehmen?',
        repairs: { 'direction-at-centre': 'Die Masse geht pro Periode zweimal durch die Mitte. Prüfe, ob die Auslenkung gleich positiv oder negativ wird.' },
      }),
      period: task('Periode aus der Anzahl', {
        prompt: 'Eine Masse an einer Feder führt 5 vollständige Schwingungen in 10 Sekunden aus. Wie groß ist die Periodendauer?',
        hint: 'Die Periodendauer ist die Zeit für eine vollständige Schwingung.',
        unit: 's',
        repairs: { 'period-frequency-swap': 'Teile die Gesamtzeit durch die Anzahl der Schwingungen, nicht umgekehrt.' },
      }),
      frequency: task('Frequenz aus der Periode', {
        prompt: 'Eine Schwingung hat eine Periodendauer von 0,25 Sekunden. Wie groß ist ihre Frequenz?',
        hint: 'Die Frequenz zählt die Schwingungen pro Sekunde.',
        unit: 'Hz',
        repairs: { 'period-frequency-swap': 'Die Frequenz ist eins geteilt durch die Periodendauer: wie viele Perioden in eine Sekunde passen.' },
      }),
      'fastest-point': task('Wo sie am schnellsten ist', {
        table: { caption: 'Auslenkung über eine Periode (Phase im Bogenmaß)', columns: ['Phase (Bogenmaß)', 'Auslenkung / Amplitude'] },
        prompt: 'Wo bewegt sich die Masse am schnellsten?',
        hint: 'Schau, wo die Kurve der Auslenkung am steilsten ist.',
        options: { centre: 'In der Mitte', ends: 'An den Umkehrpunkten', between: 'Auf halbem Weg zwischen Mitte und Umkehrpunkt' },
        repairs: { 'speed-at-extremes': 'An einem Umkehrpunkt steht die Masse einen Augenblick still; bis zur Mitte wird sie immer schneller.' },
      }),
      'amplitude-period': task('Größerer Ausschlag, gleicher Takt', {
        prompt: 'Richtig oder falsch: Verdoppelt man die Amplitude eines idealen Federpendels, verdoppelt sich seine Periodendauer.',
        hint: 'Wovon hängt die Periodendauer einer idealen Feder ab?',
        repairs: { 'amplitude-changes-period': 'Bei einer idealen Feder hängt die Periodendauer nur von der Masse und der Federhärte ab, nicht vom Ausschlag.' },
      }),
      'write-motion': task('Schreibe die Bewegung auf', {
        prompt: 'Eine Masse startet in der Mitte nach oben, mit der Amplitude 3 cm und der Periodendauer 2 s. Schreibe ihre Auslenkung in Zentimetern als Term in t (Sekunden).',
        hint: 'Nimm Amplitude mal sin(ω t), wobei ω gleich 2π geteilt durch die Periodendauer ist.',
        repairs: { 'omega-from-period': 'Im Sinus steht 2π geteilt durch die Periodendauer: 2π / 2 s ergibt π pro Sekunde, nicht 2.' },
      }),
    },
  },
  'atlas.parabola': {
    rev: 2,
    title: 'Eine Parabel verschieben',
    tasks: {
      'shift-right-down': task('Verschiebe den Scheitelpunkt', {
        table: { caption: 'Punkte auf y = x²', columns: ['x', 'y'] },
        prompt: 'Starte bei y = x². Verschiebe den Scheitelpunkt um zwei Einheiten nach rechts und eine nach unten. Die Öffnung bleibt gleich.',
        hint: 'Bei y = a(x − h)² + k liegt der Scheitelpunkt in (h, k).',
        repairs: { 'sign-of-h': 'In der Klammer dreht sich das Vorzeichen um: (x − 2)² ist null bei x = 2, also wandert die Kurve nach rechts.' },
      }, { prompt: 'Starte bei y = x². Verschiebe den Scheitelpunkt um zwei Einheiten nach links und eine Einheit nach oben. Die Öffnung bleibt gleich.', hint: 'Bei y = a(x − h)² + k liegt der Scheitelpunkt in (h, k).', repairs: { 'sign-of-h': 'In der Klammer dreht sich das Vorzeichen um: Suche das x, bei dem die Klammer null ist.' } }, { prompt: 'Starte bei y = x². Verschiebe den Scheitelpunkt um drei Einheiten nach rechts und zwei Einheiten nach unten. Die Öffnung bleibt gleich.', hint: 'Bei y = a(x − h)² + k liegt der Scheitelpunkt in (h, k).', repairs: { 'sign-of-h': 'In der Klammer dreht sich das Vorzeichen um: Suche das x, bei dem die Klammer null ist.' } }),
      'vertex-x': task('Scheitelpunkt ablesen', {
        prompt: 'Welche x-Koordinate hat der Scheitelpunkt von y = (x − 3)² + 1?',
        hint: 'Das Quadrat ist am kleinsten, nämlich null, wo die Klammer null ist.',
        repairs: { 'sign-of-h': 'Die Klammer (x − 3) ist null bei x = 3, nicht bei x = −3.' },
      }, { prompt: 'Welche x-Koordinate hat der Scheitelpunkt von y = (x + 4)² − 2?', hint: 'Das Quadrat ist am kleinsten, nämlich null, wo die Klammer null ist.', repairs: { 'sign-of-h': 'In der Klammer dreht sich das Vorzeichen um: Suche das x, bei dem die Klammer null ist.' } }, { prompt: 'Welche x-Koordinate hat der Scheitelpunkt von y = (x − 5)² + 4?', hint: 'Das Quadrat ist am kleinsten, nämlich null, wo die Klammer null ist.', repairs: { 'sign-of-h': 'In der Klammer dreht sich das Vorzeichen um: Suche das x, bei dem die Klammer null ist.' } }),
      'value-at-4': task('Verschobene Kurve auswerten', {
        prompt: 'Wie groß ist bei y = (x − 2)² − 1 der Wert y für x = 4?',
        hint: 'Rechne von innen nach außen: erst die Klammer, dann das Quadrat, dann die Verschiebung.',
        repairs: { 'sign-of-h': 'In der Klammer wird subtrahiert: 4 − 2, nicht 4 + 2.', 'forgot-square': 'Quadriere zuerst die Klammer und ziehe dann die Verschiebung ab.' },
      }, { prompt: 'Wie groß ist bei y = (x − 1)² − 3 der Wert y für x = 5?', hint: 'Rechne von innen nach außen: erst die Klammer, dann das Quadrat, dann die Verschiebung.', repairs: { 'sign-of-h': 'Setze die Zahl für x ein und lass das Vorzeichen in der Klammer, wie es dasteht.', 'forgot-square': 'Quadriere zuerst die Klammer und rechne dann die Zahl dahinter.' } }, { prompt: 'Wie groß ist bei y = (x − 3)² + 2 der Wert y für x = 7?', hint: 'Rechne von innen nach außen: erst die Klammer, dann das Quadrat, dann die Verschiebung.', repairs: { 'sign-of-h': 'Setze die Zahl für x ein und lass das Vorzeichen in der Klammer, wie es dasteht.', 'forgot-square': 'Quadriere zuerst die Klammer und rechne dann die Zahl dahinter.' } }),
      'turn-over': task('Dreh sie um', {
        prompt: 'Welche Änderung stellt y = x² auf den Kopf, ohne den Scheitelpunkt zu verschieben?',
        hint: 'Welche Zahl multipliziert das ganze Quadrat?',
        options: { 'neg-a': 'a negativ machen', 'neg-h': 'h negativ machen', 'neg-k': 'k negativ machen' },
        repairs: { 'k-flips': 'k verschiebt die Kurve nach oben oder unten. Nur das Vorzeichen von a entscheidet, ob sie nach oben oder unten geöffnet ist.' },
      }, { prompt: 'Welche dieser Parabeln ist nach unten geöffnet?\ny = (x − 2)² + 1\ny = −(x + 3)² + 4\ny = x² − 5', hint: 'Welche Zahl multipliziert das ganze Quadrat?', repairs: { 'k-flips': 'Die Zahl hinter dem Quadrat verschiebt die Kurve nach oben oder unten. Achte auf das Vorzeichen vor dem Quadrat.', 'minus-inside': 'Ein Minus in der Klammer verschiebt die Kurve zur Seite. Es dreht sie nicht um.' } }, { prompt: 'Welche dieser Parabeln ist nach unten geöffnet?\ny = −x² + 6\ny = x² − 4\ny = (x − 1)² + 2', hint: 'Welche Zahl multipliziert das ganze Quadrat?', repairs: { 'k-flips': 'Die Zahl hinter dem Quadrat verschiebt die Kurve nach oben oder unten. Achte auf das Vorzeichen vor dem Quadrat.', 'minus-inside': 'Ein Minus in der Klammer verschiebt die Kurve zur Seite. Es dreht sie nicht um.' } }),
      'write-shifted': task('Verschobene Kurve aufschreiben', {
        table: { caption: 'Die Ausgangskurve y = x²', columns: ['x', 'y'] },
        prompt: 'Die Kurve y = x² wird um zwei Einheiten nach rechts und eine nach unten verschoben. Schreibe y als Term in x.',
        hint: 'Ersetze x durch (x − h) und addiere k.',
        repairs: { 'sign-of-h': 'Um 2 nach rechts heißt (x − 2): Die Kurve erreicht die alte Scheitelhöhe bei x − 2 = 0.' },
      }, { prompt: 'Die Kurve y = x² wird um drei Einheiten nach links und zwei Einheiten nach oben verschoben. Schreibe y als Term in x.', hint: 'Ersetze x durch (x − h) und addiere k.', repairs: { 'sign-of-h': 'In der Klammer dreht sich das Vorzeichen um: Suche das x, bei dem die Klammer null ist.' } }, { prompt: 'Die Kurve y = x² wird um eine Einheit nach rechts und drei Einheiten nach oben verschoben. Schreibe y als Term in x.', hint: 'Ersetze x durch (x − h) und addiere k.', repairs: { 'sign-of-h': 'In der Klammer dreht sich das Vorzeichen um: Suche das x, bei dem die Klammer null ist.' } }),
    },
  },
  'atlas.powers-of-two': {
    rev: 2,
    title: 'Zweierpotenzen',
    tasks: {
      'bits-for-32': task('Bits für 32 Kombinationen', {
        table: { caption: 'Kombinationen von n Bits', columns: ['Bits', 'Kombinationen'] },
        prompt: 'Stelle die Zahl der Bits ein, die genau 32 verschiedene Kombinationen ergibt.',
        hint: 'Jedes weitere Bit verdoppelt die Zahl der Kombinationen.',
        repairs: { 'off-by-one': 'Zähle die Verdopplungen ab 1: Die erste ergibt 2, die zweite 4. Mach so weiter.' },
      }),
      'byte-values': task('Werte eines Bytes', {
        prompt: 'Wie viele verschiedene Werte können 8 Bits darstellen?',
        hint: 'Multipliziere 2 mit sich selbst, einmal für jedes Bit.',
        repairs: {
          'multiply-instead-of-power': '8 Bits ergeben nicht 2 × 8: Jedes Bit verdoppelt die Anzahl, also wird 2 achtmal mit sich selbst multipliziert.',
          'largest-value-for-count': '255 ist der größte Wert; zählt man die 0 mit, gibt es einen Wert mehr.',
        },
      }),
      'add-a-bit': task('Ein Bit mehr', {
        prompt: 'Ein Bit mehr in einem Code…',
        hint: 'Jede alte Kombination kann jetzt auf 0 oder auf 1 enden.',
        options: { doubles: 'verdoppelt die Zahl der Kombinationen', 'plus-one': 'fügt eine Kombination hinzu', 'plus-two': 'fügt zwei Kombinationen hinzu' },
        repairs: { 'linear-growth': 'Jede alte Kombination kommt zweimal vor, einmal mit 0 und einmal mit 1 am Ende, die Anzahl verdoppelt sich also.' },
      }),
      'two-to-ten': task('Zwei hoch zehn', {
        prompt: 'Wie groß ist 2^10?',
        hint: 'Beginne bei 2^8 = 256 und verdopple zweimal.',
        repairs: {
          'multiply-instead-of-power': '2^10 bedeutet zehn Faktoren 2 miteinander multipliziert, nicht 2 × 10.',
          'decimal-kilo': '2^10 liegt nahe bei tausend, ist aber nicht genau tausend: Multipliziere die Zweien aus.',
        },
      }),
      'order-powers': task('Potenzen ordnen', {
        prompt: 'Ordne diese Zahlen von der kleinsten zur größten.',
        hint: 'Schreibe jede als Produkt aus und vergleiche dann.',
        repairs: { 'base-exponent-swap': '2³ heißt 2 × 2 × 2 = 8, während 3² 3 × 3 = 9 heißt: Multipliziert wird die Basis, der Exponent zählt die Faktoren.' },
      }),
      'zero-exponent': task('Null Bits', {
        prompt: 'Richtig oder falsch: 2⁰ = 0.',
        hint: 'Ein Bit weniger halbiert die Zahl der Kombinationen. Halbiere 2¹.',
        repairs: { 'zero-exponent': 'Ein Schritt nach unten von 2¹ = 2 halbiert, also ist 2⁰ = 1: Auch null Bits erlauben eine Kombination, den leeren Code.' },
      }),
      'count-expr': task('Kombinationen von n Bits', {
        prompt: 'Schreibe die Zahl der Kombinationen von n Bits als Term in n.',
        hint: 'Jedes Bit multipliziert die Anzahl mit 2.',
        repairs: { 'multiply-instead-of-power': 'Die Bits multiplizieren die Anzahl immer wieder mit 2; 2 × n addiert nur 2 je Bit.' },
      }),
    },
  },
  'atlas.solids': {
    rev: 2,
    title: 'Körperlabor: Zylinder und Kegel',
    tasks: {
      'cylinder-volume': task('Volumen eines Zylinders', { table: { caption: 'Schnittfläche auf verschiedenen Höhen', columns: ['Schnitthöhe (%)', 'Fläche / π (cm²)'] }, prompt: 'Der Zylinder hat den Radius 3 cm und die Höhe 6 cm. Sein Volumen ist ein Vielfaches von π cm³. Welches Vielfache?', hint: 'Jeder waagerechte Schnitt durch einen Zylinder ist der Grundkreis mit der Fläche πr². Staple diese Fläche über die ganze Höhe.', repairs: { 'radius-not-squared': 'Die Grundfläche ist π mal Radius zum Quadrat: 3 × 3 = 9, nicht 3.' } }),
      'predict-cone': task('Den Kegel vorhersagen', { prompt: 'Ersetze den Zylinder durch einen Kegel mit gleicher Grundfläche und gleicher Höhe. Was passiert mit dem Volumen?', hint: 'Sieh dir die Schnittflächen eines Kegels an: Sie schrumpfen zur Spitze hin, und zwar schneller als geradlinig.', options: { same: 'Es bleibt gleich', half: 'Es halbiert sich', third: 'Es sinkt auf ein Drittel' }, repairs: { 'cone-half-cylinder': 'Der Schnittradius fällt geradlinig, die Schnittfläche aber mit seinem Quadrat, deshalb behält der Kegel weniger als die Hälfte: ein Drittel.' } }),
      'cone-volume': task('Volumen eines Kegels', { table: { caption: 'Schnittfläche auf verschiedenen Höhen', columns: ['Schnitthöhe (%)', 'Fläche / π (cm²)'] }, prompt: 'Der Kegel hat den Radius 3 cm und die Höhe 6 cm. Sein Volumen ist ein Vielfaches von π cm³. Welches Vielfache?', hint: 'Ein Kegel fasst ein Drittel des Zylinders mit gleicher Grundfläche und Höhe.', repairs: { 'cone-half-cylinder': 'Die Hälfte des Zylinders wäre 27. Die Schnittflächen fallen mit dem Quadrat der verbleibenden Höhe, deshalb fasst der Kegel ein Drittel des Zylinders.', 'cone-as-cylinder': '54 ist der Zylinder mit gleicher Grundfläche und Höhe. Der Kegel läuft spitz zu und fasst deshalb weniger.' } }),
      'cone-slice': task('Schnitt auf halber Höhe', { table: { caption: 'Schnittfläche auf verschiedenen Höhen', columns: ['Schnitthöhe (%)', 'Fläche / π (cm²)'] }, prompt: 'Ein Kegel hat den Radius 4 cm und die Höhe 8 cm. Schneide ihn auf halber Höhe waagerecht durch. Der Schnitt ist ein Kreis, dessen Fläche ein Vielfaches von π cm² ist. Welches Vielfache?', hint: 'Auf halber Höhe ist der Schnittradius halb so groß wie der Grundradius. Die Fläche wächst mit dem Quadrat des Radius.', repairs: { 'area-scales-linearly': 'Der halbe Radius ergibt ein Viertel der Fläche, nicht die Hälfte.' } }),
      'cone-formula': task('Die Kegelformel', { prompt: 'Schreibe das Volumen eines Kegels, geteilt durch π, als Term in seinem Radius r und seiner Höhe h.', hint: 'Beginne mit dem Zylinder, r²h, und nimm den Anteil, den ein Kegel behält.', repairs: { 'cone-half-cylinder': 'Ein Kegel behält ein Drittel des Zylinders r²h, nicht die Hälfte.', 'radius-not-squared': 'Die Grundfläche wächst mit dem Quadrat des Radius: r², nicht r.' } }),
    },
  },
}

// German texts of packs/lessons/derivative.json: by task id, version, option key and misconception tag.
import type { PackText } from '../types'

const text: PackText = {
  rev: 1,
  title: 'Die Ableitung als Steigung',
  tasks: {
    average: {
      title: 'Tempo zwischen zwei Zeitpunkten',
      versions: [
        {
          prompt: 'Eine Kugel rollt eine Rampe hinunter: Nach t Sekunden hat sie t² Meter zurückgelegt. Wie groß ist ihre mittlere Geschwindigkeit zwischen Sekunde 1 und Sekunde 4?',
          hint: 'Die mittlere Geschwindigkeit ist der dazwischen zurückgelegte Weg, geteilt durch die dazwischen vergangene Zeit.',
          repairs: {
            'not-divided': 'Das sind die Meter, die dazwischen zurückgelegt werden. Eine Geschwindigkeit gibt Meter pro Sekunde an, also teile sie durch die vergangenen Sekunden.',
            'from-start': 'Das ist die mittlere Geschwindigkeit von Anfang an. Gefragt ist nur nach der Zeit ab Sekunde 1.',
            'wrong-time': 'Die Meter stimmen, aber dafür hat die Kugel 3 s gebraucht, nicht 4 s.',
          },
        },
        {
          prompt: 'Eine Kugel rollt eine Rampe hinunter: Nach t Sekunden hat sie t² Meter zurückgelegt. Wie groß ist ihre mittlere Geschwindigkeit zwischen Sekunde 2 und Sekunde 5?',
          hint: 'Die mittlere Geschwindigkeit ist der dazwischen zurückgelegte Weg, geteilt durch die dazwischen vergangene Zeit.',
          repairs: {
            'not-divided': 'Das sind die Meter, die dazwischen zurückgelegt werden. Eine Geschwindigkeit gibt Meter pro Sekunde an, also teile sie durch die vergangenen Sekunden.',
            'from-start': 'Das ist die mittlere Geschwindigkeit von Anfang an. Gefragt ist nur nach der Zeit ab Sekunde 2.',
            'wrong-time': 'Die Meter stimmen, aber dafür hat die Kugel 3 s gebraucht, nicht 5 s.',
          },
        },
        {
          prompt: 'Eine Kugel rollt eine Rampe hinunter: Nach t Sekunden hat sie t² Meter zurückgelegt. Wie groß ist ihre mittlere Geschwindigkeit zwischen Sekunde 3 und Sekunde 5?',
          hint: 'Die mittlere Geschwindigkeit ist der dazwischen zurückgelegte Weg, geteilt durch die dazwischen vergangene Zeit.',
          repairs: {
            'not-divided': 'Das sind die Meter, die dazwischen zurückgelegt werden. Eine Geschwindigkeit gibt Meter pro Sekunde an, also teile sie durch die vergangenen Sekunden.',
            'from-start': 'Das ist die mittlere Geschwindigkeit von Anfang an. Gefragt ist nur nach der Zeit ab Sekunde 3.',
            'wrong-time': 'Die Meter stimmen, aber dafür hat die Kugel 2 s gebraucht, nicht 5 s.',
          },
        },
        {
          prompt: 'Eine Kugel rollt eine Rampe hinunter: Nach t Sekunden hat sie t² Meter zurückgelegt. Wie groß ist ihre mittlere Geschwindigkeit zwischen Sekunde 1 und Sekunde 3?',
          hint: 'Die mittlere Geschwindigkeit ist der dazwischen zurückgelegte Weg, geteilt durch die dazwischen vergangene Zeit.',
          repairs: {
            'not-divided': 'Das sind die Meter, die dazwischen zurückgelegt werden. Eine Geschwindigkeit gibt Meter pro Sekunde an, also teile sie durch die vergangenen Sekunden.',
            'from-start': 'Das ist die mittlere Geschwindigkeit von Anfang an. Gefragt ist nur nach der Zeit ab Sekunde 1.',
          },
        },
      ],
    },
    simplify: {
      title: 'Kürze das h',
      versions: [
        {
          prompt: 'Sei f(x) = x². Vereinfache (f(3 + h) − f(3)) / h, wobei h nicht 0 ist. Schreibe das Ergebnis mit h.',
          hint: 'Löse das Quadrat auf, subtrahiere und teile erst dann jeden Summanden durch h.',
          repairs: {
            'h-dropped': 'Das ist der Wert, dem die Steigung zustrebt. Solange h nicht 0 ist, bleibt noch ein Teil mit h übrig: Behalte ihn.',
            'not-divided': 'Das ist der Zähler. Seine beiden Summanden müssen noch durch h geteilt werden.',
            'square-of-sum': 'Das mittlere Glied fehlt: (3 + h)² ist 9 + 6h + h², nicht 9 + h².',
          },
        },
        {
          prompt: 'Sei f(x) = x². Vereinfache (f(5 + h) − f(5)) / h, wobei h nicht 0 ist. Schreibe das Ergebnis mit h.',
          hint: 'Löse das Quadrat auf, subtrahiere und teile erst dann jeden Summanden durch h.',
          repairs: {
            'h-dropped': 'Das ist der Wert, dem die Steigung zustrebt. Solange h nicht 0 ist, bleibt noch ein Teil mit h übrig: Behalte ihn.',
            'not-divided': 'Das ist der Zähler. Seine beiden Summanden müssen noch durch h geteilt werden.',
            'square-of-sum': 'Das mittlere Glied fehlt: (5 + h)² ist 25 + 10h + h², nicht 25 + h².',
          },
        },
        {
          prompt: 'Sei f(x) = 2x². Vereinfache (f(1 + h) − f(1)) / h, wobei h nicht 0 ist. Schreibe das Ergebnis mit h.',
          hint: 'Löse das Quadrat auf, subtrahiere und teile erst dann jeden Summanden durch h.',
          repairs: {
            'h-dropped': 'Das ist der Wert, dem die Steigung zustrebt. Solange h nicht 0 ist, bleibt noch ein Teil mit h übrig: Behalte ihn.',
            'not-divided': 'Das ist der Zähler. Seine beiden Summanden müssen noch durch h geteilt werden.',
            'square-of-sum': 'Das mittlere Glied fehlt: 2(1 + h)² ist 2 + 4h + 2h², nicht 2 + 2h².',
          },
        },
        {
          prompt: 'Sei f(x) = x² + 7. Vereinfache (f(4 + h) − f(4)) / h, wobei h nicht 0 ist. Schreibe das Ergebnis mit h.',
          hint: 'Löse das Quadrat auf, subtrahiere und teile erst dann jeden Summanden durch h.',
          repairs: {
            'h-dropped': 'Das ist der Wert, dem die Steigung zustrebt. Solange h nicht 0 ist, bleibt noch ein Teil mit h übrig: Behalte ihn.',
            'not-divided': 'Das ist der Zähler. Seine beiden Summanden müssen noch durch h geteilt werden.',
            'square-of-sum': 'Das mittlere Glied fehlt: (4 + h)² ist 16 + 8h + h², nicht 16 + h².',
          },
        },
      ],
    },
    'zero-over-zero': {
      title: 'Finde den Fehler',
      versions: [
        {
          prompt: 'Eine Kugel hat nach t Sekunden t² Meter zurückgelegt. Sam sucht ihre Geschwindigkeit bei Sekunde 3. Er setzt in (f(3 + h) − f(3)) / h sofort h = 0 ein, bekommt 0/0 und schreibt: Die Geschwindigkeit ist 0. Was ist schiefgelaufen?',
          hint: '0/0 ist keine Zahl. Was muss mit h geschehen, bevor es gegen null gehen darf?',
          options: {
            cancel: '0/0 ist keine Antwort: erst h kürzen, dann gegen null gehen lassen',
            average: 'Er hätte 9 Meter durch 3 Sekunden teilen sollen',
            none: 'In einem Augenblick gibt es kein Tempo, also nichts zu berechnen',
            one: 'Er hätte h = 1 nehmen sollen, den kleinsten Schritt',
          },
          repairs: {
            average: '9/3 = 3 m/s ist der Mittelwert seit dem Start. Anfangs war die Kugel langsamer, also ist sie bei Sekunde 3 schneller als das.',
            none: 'Ein Tacho zeigt in jedem Augenblick eine Zahl. Es ist der Wert, dem die mittleren Geschwindigkeiten zustreben, wenn die Zeitspanne schrumpft.',
            one: 'h muss keine ganze Zahl von Sekunden sein. Es kann 0,1 oder 0,001 sein, und je kleiner es ist, desto näher kommst du.',
          },
        },
        {
          prompt: 'Eine Kugel hat nach t Sekunden t² Meter zurückgelegt. Für Sekunde 5 hat Kim die Steigung zu 10 + h vereinfacht, h = 1 als kleinsten Schritt eingesetzt und geschrieben: Die Geschwindigkeit ist 11 m/s. Was ist schiefgelaufen?',
          hint: 'Setze in 10 + h einmal h = 0,1 und einmal h = 0,01 ein. Wohin streben die Werte?',
          options: {
            limit: 'Es gibt kein kleinstes h: 10 + h kommt der 10 beliebig nahe',
            divide: '10 + h hätte noch durch h geteilt werden müssen',
            zero: 'h = 0 hätte gleich am Anfang eingesetzt werden müssen',
            fine: 'Gar nichts: 11 m/s ist richtig',
          },
          repairs: {
            divide: 'Die Division ist schon erledigt: 10h + h² geteilt durch h ist genau 10 + h.',
            zero: 'Gleich am Anfang ergibt h = 0 nur 0/0, und das sagt nichts aus. Darum wird h zuerst gekürzt.',
            fine: '11 m/s ist der Mittelwert über die ganze folgende Sekunde, in der die Kugel immer schneller wird. Genau bei Sekunde 5 ist sie langsamer.',
          },
        },
        {
          prompt: 'Eine Kugel hat nach t Sekunden t² Meter zurückgelegt. Für die Geschwindigkeit bei Sekunde 5 teilt Lee 25 Meter durch 5 Sekunden und erhält 5 m/s. Was ist schiefgelaufen?',
          hint: 'War die Kugel alle fünf Sekunden lang gleich schnell?',
          options: {
            average: '5 m/s ist der Mittelwert seit dem Start, und die Kugel wird schneller',
            subtract: 'Er hätte subtrahieren müssen: 25 − 5 = 20',
            none: 'In einem einzigen Augenblick ist die Geschwindigkeit 0',
            fine: 'Gar nichts: Geschwindigkeit ist Weg geteilt durch Zeit',
          },
          repairs: {
            subtract: 'Meter minus Sekunden ergibt keinen Sinn. Geschwindigkeit ist Weg geteilt durch Zeit, nur eben durch eine sehr kurze Zeit um Sekunde 5.',
            none: 'In einem Augenblick legt die Kugel 0 Meter zurück, aber in 0 Sekunden. Das ist 0/0 und nicht die Geschwindigkeit 0.',
            fine: 'Das klappt nur, solange die Geschwindigkeit gleich bleibt. Diese Kugel startet aus der Ruhe und schafft jede Sekunde mehr Meter.',
          },
        },
      ],
    },
    'slope-graph': {
      title: 'Vom Graphen zur Steigung',
      versions: [
        {
          prompt: 'Wasser läuft in eine Wanne: Der Pegel steigt erst schnell, dann immer langsamer und bleibt schließlich gleich. Was macht die Ableitung des Pegels?',
          hint: 'Achte nicht darauf, wie hoch das Wasser steht. Frag nur, wie schnell sich der Pegel in jedem Moment ändert.',
          options: {
            fall: 'Sie beginnt hoch, sinkt auf null und bleibt bei null',
            copy: 'Sie wächst und bleibt dann auf ihrem höchsten Wert',
            negative: 'Sie beginnt hoch, sinkt und fällt bis unter null',
            const: 'Sie bleibt durchgehend auf einem Wert über null',
          },
          repairs: {
            copy: 'Das ist der Pegel selbst. Die Ableitung zeigt, wie schnell er sich ändert, und am Ende ändert er sich gar nicht.',
            negative: 'Unter null hieße, dass das Wasser sinkt. Es steigt nur langsamer, die Ableitung ist also klein, aber nicht negativ.',
            const: 'Ein fester Wert hieße, dass der Pegel immer gleich schnell steigt. Hier steigt er immer langsamer.',
          },
        },
        {
          prompt: 'Ein Ball wird senkrecht nach oben geworfen und auf gleicher Höhe wieder gefangen. Was macht die Ableitung seiner Höhe während des Flugs?',
          hint: 'Frag dich, wo die Höhe wächst, wo sie für einen Moment stillsteht und wo sie abnimmt.',
          options: {
            cross: 'Sie beginnt über null, geht ganz oben durch null und endet unter null',
            copy: 'Sie beginnt bei null, ist ganz oben am größten und endet bei null',
            positive: 'Sie bleibt über null, weil die Höhe niemals negativ ist',
            vee: 'Sie ist am Anfang und am Ende groß und nie unter null',
          },
          repairs: {
            copy: 'Das ist die Höhe selbst. Ganz oben steht der Ball für einen Moment still, dort ist die Ableitung also 0.',
            positive: 'Das Vorzeichen der Ableitung sagt nichts über die Höhe, sondern über die Richtung: Auf dem Weg nach unten nimmt die Höhe ab.',
            vee: 'So ändert sich das Tempo des Balls, wenn man die Richtung weglässt. Auf dem Weg nach unten nimmt die Höhe ab, also ist die Ableitung negativ.',
          },
        },
        {
          prompt: 'Ein Ballon sinkt: erst schnell, dann immer langsamer, und schließlich liegt er am Boden. Was macht die Ableitung seiner Höhe?',
          hint: 'Welches Vorzeichen hat die Ableitung, während die Höhe abnimmt? Und wie groß ist sie, wenn sich nichts ändert?',
          options: {
            climb: 'Sie beginnt unter null, steigt bis null und bleibt dort',
            copy: 'Sie beginnt hoch, sinkt und bleibt bei null',
            more: 'Sie beginnt bei null und sinkt immer tiefer',
            const: 'Sie bleibt durchgehend auf einem Wert unter null',
          },
          repairs: {
            copy: 'Das ist die Höhe selbst. Während der Ballon sinkt, nimmt seine Höhe ab, die Ableitung ist also unter null.',
            more: 'Das wäre ein Ballon, der immer schneller fällt. Dieser wird langsamer, also kehrt die Ableitung zu null zurück.',
            const: 'Ein fester Wert hieße, dass er die ganze Zeit gleich schnell sinkt. Hier wird er langsamer.',
          },
        },
      ],
    },
    nearby: {
      title: 'Ein Blick voraus',
      versions: [
        {
          prompt: 'Um 14:00 Uhr ist ein Handy zu 80 % geladen, und die Ableitung des Ladestands ist −12 % pro Stunde. Wie viel ist um 14:10 Uhr noch übrig, wenn sich die Änderungsrate kaum ändert?',
          hint: 'Die Ableitung sagt, wie viel sich in einer Zeiteinheit ändert. Überlege, welcher Teil dieser Einheit vergangen ist.',
          repairs: {
            'whole-unit': 'Das ist der Ladestand nach einer ganzen Stunde. Vergangen sind nur 10 Minuten, ein Sechstel davon.',
            'wrong-sign': 'Die Ableitung ist negativ: Der Ladestand sinkt, er steigt nicht.',
            'units-mixed': '12 ist die Änderung in einer Stunde, nicht in einer Minute. 10 Minuten sind ein Sechstel einer Stunde.',
          },
        },
        {
          prompt: 'Eine Tasse Tee hat 70 °C, und die Ableitung der Temperatur ist −3 °C pro Minute. Wie warm ist der Tee nach 20 Sekunden, wenn sich die Änderungsrate kaum ändert?',
          hint: 'Die Ableitung sagt, wie viel sich in einer Zeiteinheit ändert. Überlege, welcher Teil dieser Einheit vergangen ist.',
          repairs: {
            'whole-unit': 'Das ist die Temperatur nach einer ganzen Minute. Vergangen sind nur 20 Sekunden, ein Drittel davon.',
            'wrong-sign': 'Die Ableitung ist negativ: Der Tee kühlt ab.',
            'units-mixed': '3 ist die Änderung in einer Minute, nicht in einer Sekunde. 20 Sekunden sind ein Drittel einer Minute.',
          },
        },
        {
          prompt: 'Ein Tank enthält 200 Liter, und die Ableitung des Volumens ist 30 Liter pro Stunde. Wie viel enthält er nach 10 Minuten, wenn sich die Änderungsrate kaum ändert?',
          hint: 'Die Ableitung sagt, wie viel sich in einer Zeiteinheit ändert. Überlege, welcher Teil dieser Einheit vergangen ist.',
          unit: 'l',
          repairs: {
            'whole-unit': 'Das ist das Volumen nach einer ganzen Stunde. Vergangen sind nur 10 Minuten, ein Sechstel davon.',
            'wrong-sign': 'Die Ableitung ist positiv: Der Tank füllt sich.',
            'units-mixed': '30 ist die Änderung in einer Stunde, nicht in einer Minute. 10 Minuten sind ein Sechstel einer Stunde.',
          },
        },
        {
          prompt: 'Ein Flugzeug ist in 9000 Metern Höhe, und die Ableitung seiner Höhe ist −600 Meter pro Minute. Wie hoch ist es nach 15 Sekunden, wenn sich die Änderungsrate kaum ändert?',
          hint: 'Die Ableitung sagt, wie viel sich in einer Zeiteinheit ändert. Überlege, welcher Teil dieser Einheit vergangen ist.',
          repairs: {
            'whole-unit': 'Das ist die Höhe nach einer ganzen Minute. Vergangen sind nur 15 Sekunden, ein Viertel davon.',
            'wrong-sign': 'Die Ableitung ist negativ: Das Flugzeug sinkt.',
            'units-mixed': '600 ist die Änderung in einer Minute, nicht in einer Sekunde. 15 Sekunden sind ein Viertel einer Minute.',
          },
        },
      ],
    },
    corner: {
      title: 'Ein scharfer Knick',
      versions: [
        {
          prompt: 'Ein Taxi kostet 5 Euro für die ersten 3 km und danach 2 Euro für jeden weiteren Kilometer. Wie groß ist die Ableitung des Preises bei genau 3 km?',
          hint: 'Bestimme die Steigung knapp links von dieser Stelle und knapp rechts davon. Stimmen sie überein?',
          options: {
            none: 'Es gibt sie nicht: links 0, rechts 2',
            mean: 'Sie ist 1, genau in der Mitte zwischen 0 und 2',
            right: 'Sie ist 2, weil der Taxameter schon weiterzählt',
            left: 'Sie ist 0, weil der Preis noch 5 Euro beträgt',
          },
          repairs: {
            mean: 'Weder links noch rechts verläuft dieser Graph entlang einer Geraden mit der Steigung 1. Der Mittelwert zweier Steigungen ist nicht die Steigung der Kurve.',
            right: '2 stimmt kurz nach 3 km. Von der anderen Seite kommst du auf 0, es gibt also keine einzelne Zahl.',
            left: '0 stimmt kurz vor 3 km. Von der anderen Seite kommst du auf 2, es gibt also keine einzelne Zahl.',
          },
        },
        {
          prompt: 'Sei f(x) = |x − 4|. Wie groß ist die Ableitung bei x = 4?',
          hint: 'Bestimme die Steigung knapp links von dieser Stelle und knapp rechts davon. Stimmen sie überein?',
          options: {
            none: 'Es gibt sie nicht: links −1, rechts 1',
            mean: 'Sie ist 0, genau in der Mitte zwischen −1 und 1',
            right: 'Sie ist 1, weil der Graph von dort an steigt',
            left: 'Sie ist 0, weil hier der tiefste Punkt liegt',
          },
          repairs: {
            mean: 'Eine waagerechte Gerade schmiegt sich hier nicht an den Graphen, so genau du auch hinsiehst. Der Mittelwert zweier Steigungen ist nicht die Steigung der Kurve.',
            right: '1 stimmt rechts von 4. Von links kommst du auf −1, es gibt also keine einzelne Zahl.',
            left: 'Am Boden einer glatten Kurve ist die Steigung 0. Hier aber ist der Boden ein scharfer Knick, und er bleibt bei jeder Vergrößerung scharf.',
          },
        },
        {
          prompt: 'In eine Wanne laufen 6 Liter Wasser pro Minute. Bei Minute 5 wird der Hahn schlagartig zugedreht. Wie groß ist die Ableitung des Volumens genau bei Minute 5?',
          hint: 'Bestimme die Steigung knapp links von dieser Stelle und knapp rechts davon. Stimmen sie überein?',
          options: {
            none: 'Es gibt sie nicht: links 6, rechts 0',
            mean: 'Sie ist 3, genau in der Mitte zwischen 6 und 0',
            right: 'Sie ist 0, weil der Hahn schon zugedreht ist',
            left: 'Sie ist 6, weil das Wasser eben noch lief',
          },
          repairs: {
            mean: 'Zu keinem Zeitpunkt lief das Wasser mit 3 Litern pro Minute. Der Mittelwert zweier Steigungen ist nicht die Steigung der Kurve.',
            right: '0 stimmt kurz nach Minute 5. Von der anderen Seite kommst du auf 6, es gibt also keine einzelne Zahl.',
            left: '6 stimmt kurz vor Minute 5. Von der anderen Seite kommst du auf 0, es gibt also keine einzelne Zahl.',
          },
        },
      ],
    },
  },
}

export default text

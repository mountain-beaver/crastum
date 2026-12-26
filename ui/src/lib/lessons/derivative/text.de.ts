import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import type { Words } from './words'
import { de as words } from './words.de'

const text: LessonText<Section, Reply, Words> = {
  lead: 'Wie schnell ist etwas in einem einzigen Augenblick?',
  predict: {
    title: 'Was der Tacho anzeigt',
    text: String.raw`Ein Zug verlässt den Bahnhof. Nach $t$ Sekunden hat er $t^2$ Meter zurückgelegt. Was zeigt sein Tacho genau bei Sekunde 2?

In einem einzigen Augenblick fährt der Zug null Meter in null Sekunden, und da gibt es nichts zu teilen. Trotzdem steht die Nadel auf einem bestimmten Wert.

Dreh die Gerade, bis sie in dieselbe Richtung läuft wie die Kurve an dieser Stelle. Wie steil sie dann ist, das ist deine Schätzung.`,
    commit: 'Das ist meine Schätzung',
    replies: {
      close: 'Deine Gerade: {value} m/s. Der Tacho zeigt 4. Mit dem Auge trifft man diese Zahl erstaunlich gut. Jetzt lernen wir, sie zu berechnen.',
      steep: 'Deine Gerade: {value} m/s. Der Tacho zeigt 4. Sieh dir an, wie die Gerade jetzt liegt: Sie schmiegt sich an dieser Stelle an die Kurve. Deine hat die Kurve geschnitten und ist nach oben davongelaufen. Jetzt lernen wir, diese Zahl zu berechnen.',
      flat: 'Deine Gerade: {value} m/s. Der Tacho zeigt 4. Sieh dir an, wie die Gerade jetzt liegt: Sie schmiegt sich an dieser Stelle an die Kurve. Deine hat die Kurve geschnitten und ist zurückgeblieben. Jetzt lernen wir, diese Zahl zu berechnen.',
    },
  },
  sections: {
    secant: {
      title: 'Zwei Punkte statt nur eines',
      text: String.raw`Für eine Geschwindigkeit reicht ein Punkt nicht, also nimm zwei: Sekunde 2 und einen Moment [[1:$h$ Sekunden später]]. Dazwischen fährt der Zug [[2:noch ein paar Meter]]. Schreibe $f(t) = t^2$ für die Meter nach $t$ Sekunden. Teile das eine durch das andere, und du hast die mittlere Geschwindigkeit. Im Bild ist das die [[3:Steigung]] der Sekante, also der Geraden durch beide Punkte:

$$\hl{3}{\text{Steigung}} = \frac{\hl{2}{f(2+h)-f(2)}}{\hl{1}{h}}$$

Über Sekunde 2 selbst sagt dieser Mittelwert nicht ganz die Wahrheit, denn der Zug wird immer schneller. Aber je näher der zweite Punkt liegt, desto weniger Zeit bleibt zum Beschleunigen.`,
      goal: {
        ask: 'Rück den zweiten Punkt näher heran, bis die Steigung unter 4,1 fällt.',
        done: 'Die Steigung nähert sich der 4. Zusammenfallen dürfen die Punkte aber nicht: Durch einen einzigen Punkt kann man jede beliebige Gerade legen.',
      },
    },
    zoom: {
      title: 'Wohin das Ganze strebt',
      text: String.raw`Jetzt mit Buchstaben. Solange [[1:$h$]] nicht null ist, darfst du dadurch teilen, und es kürzt sich weg:

$$\frac{(2+h)^2-4}{\hl{1}{h}} = \frac{4h+h^2}{\hl{1}{h}} = 4+\hl{1}{h}$$

Je kleiner [[1:$h$]], desto näher liegt die [[3:Steigung]] an 4, so nah du willst. Diese Zahl heißt **Ableitung**, man schreibt $\hl{3}{f'(2)} = 4$.

Das Bild sagt dasselbe. Betrachte den Punkt unter der Lupe: Die Kurve streckt sich und schmiegt sich an eine einzige Gerade, die [[3:Tangente]].`,
      goal: {
        ask: 'Vergrößere, bis du Kurve und Gerade nicht mehr unterscheiden kannst.',
        done: 'Darum ist die Ableitung so praktisch: Auf einem kleinen Stück darfst du jede glatte Kurve durch eine Gerade ersetzen, und mit Geraden rechnet es sich leicht.',
      },
    },
    trace: {
      title: 'Eine Steigung an jeder Stelle',
      text: String.raw`Bisher stand der Punkt still. Führe ihn jetzt eine Kurve entlang und sieh in die untere Hälfte: Dort wird für jede Stelle die [[3:Steigung]] gezeichnet, nicht die Höhe. So entsteht eine neue Kurve, $\hl{3}{f'(x)}$.

So liest man sie. Wo die obere Kurve steigt, liegt die untere über null. Wo sie fällt, unter null. Auf der Kuppe und in der Talsohle liegt die [[3:Tangente]] waagerecht, und $\hl{3}{f'(x)}$ ist null. Die Höhe spielt keine Rolle: Auch ein hohes Plateau ist flach.`,
      goal: {
        ask: 'Führe den Punkt an eine Stelle mit der Steigung null.',
        done: 'Hier kehrt die Kurve um. So findet man die höchsten und die tiefsten Stellen, ohne alle durchzuprobieren.',
      },
    },
    corner: {
      title: 'Wo es keine Tangente gibt',
      text: String.raw`Eine Lupe hilft nicht immer. Nimm einen scharfen Knick, $f(x) = |x|$. Liegt der zweite Punkt rechts, ist die [[3:Steigung]] 1, liegt er links, ist sie −1. So genau du auch hinsiehst, der Knick bleibt ein Knick. Es gibt keine einzelne Zahl, also hat die Funktion an dieser Stelle keine Ableitung.

Eine Kurve kann fast überall glatt sein und trotzdem so eine Stelle haben: ein Ball, der auf den Boden prallt, eine Rechnung, bei der ab einer bestimmten Menge ein anderer Tarif gilt.`,
      goal: {
        ask: 'Schiebe den zweiten Punkt über den Knick hinweg und vergleiche die Steigungen.',
        done: 'Mitten zwischen −1 und 1 liegt 0, doch auch die passt nicht: Keine waagerechte Gerade schmiegt sich je an diesen Knick.',
      },
    },
  },
  limits: 'Echte Messungen kommen in Schritten, etwa einmal pro Sekunde, und ein kleineres h als diesen Abstand gibt es dann nicht. Ist h aber winzig, wird der Messfehler größer als die Strecke selbst. In der Praxis wählt man h klein, aber nicht so klein wie möglich.',
  uses: 'Der Tacho eines Autos macht, was du mit dem zweiten Punkt gemacht hast: Er zählt, wie weit sich das Rad in kurzer Zeit gedreht hat, und teilt.',
  keep: 'Die Ableitung ist die Steigung einer Kurve in einem Punkt: die Zahl, der die Steigung durch zwei Punkte zustrebt, wenn diese zusammenrücken.',
  next: { title: 'Die Kettenregel', why: 'Welche Steigung entsteht, wenn eine Größe eine zweite antreibt und diese eine dritte?' },
  words,
}

export default text

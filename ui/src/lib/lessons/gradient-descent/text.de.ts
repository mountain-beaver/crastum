import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import type { Words } from './words'
import { de as words } from './words.de'

const text: LessonText<Section, Reply, Words> = {
  lead: 'Wie eine Maschine den tiefsten Punkt findet, ohne ihn zu sehen.',
  predict: {
    title: 'Im Nebel',
    text: 'Du stehst in dichtem Nebel an einem Hang. Unter deinen Füßen spürst du den Boden, sehen kannst du nur wenige Schritte weit. Du suchst die tiefste Stelle der ganzen Gegend. Zu deiner Rechten geht es bergab.\n\nWo liegt diese tiefste Stelle?',
    options: { left: 'Links', right: 'Rechts', unknown: 'Von hier aus kann ich es nicht sagen' },
    replies: {
      right: 'Der Nebel ist weg. Rechts liegt ein Tal, aber das tiefste lag links, hinter dem Hügel. Die Steigung unter deinen Füßen war ehrlich, was den nächsten Schritt angeht. Über die ganze Gegend hat sie nichts verraten.',
      left: 'Sie liegt links, hinter dem Hügel. Doch das hat dir nicht der Boden verraten, denn er hat dich nach rechts gezogen. Die Steigung unter deinen Füßen ist ehrlich, was den nächsten Schritt angeht, und sagt nichts über die ganze Gegend.',
      unknown: 'Das hätte niemand gekonnt. Die Steigung unter deinen Füßen ist ehrlich, was den nächsten Schritt angeht, und sagt nichts über die ganze Gegend. Wärst du nach rechts hinuntergegangen, hättest du das tiefste Tal verpasst.',
    },
  },
  sections: {
    rule: {
      title: 'Ein Schritt gegen die Steigung',
      text: String.raw`So lernt fast jedes neuronale Netz. Stell dir ein Modell mit einem einzigen [[1:Regler]] $\hl{1}{w}$ vor. Die Kugel zeigt, wie er eingestellt ist, ihre Höhe zeigt den **Verlust**: wie schlecht das Modell seine Aufgabe erfüllt. Wir wollen nach unten.

Die Maschine sieht die Kurve nicht. Sie kennt nur die [[2:Steigung]] dort, wo sie steht. Ist sie positiv, steigt die Kurve nach rechts an, also geht es nach links. Ist sie negativ, geht es nach rechts. Darum wird die Steigung abgezogen:

$$\hl{1}{w} \leftarrow \hl{1}{w} - \hl{3}{\eta} \cdot \hl{2}{L'(w)}$$

Die [[3:Schrittweite]] $\hl{3}{\eta}$ (sprich „Eta“) wählst du selbst.`,
      goal: {
        ask: 'Setz die Kugel links oder rechts an und mach Schritte, bis sie unten zur Ruhe kommt.',
        done: 'Die Regel hast du nie geändert, und doch wurden die Schritte von selbst kürzer. Nahe am tiefsten Punkt ist die Steigung fast null und der Schritt damit auch.',
      },
    },
    size: {
      title: 'Zu klein, zu groß',
      text: String.raw`Die Regel bleibt, jetzt entscheidet allein die [[3:Schrittweite]]. Ist sie winzig, kriecht die Kugel, und du bezahlst mit Zeit. Ist sie größer, kommt die Kugel in wenigen Schritten an. Noch größer, und sie fliegt über den tiefsten Punkt hinweg und landet auf der gegenüberliegenden Seite.

Hier lauert die Falle. Ist diese Seite steiler, ist dort die [[2:Steigung]] größer, also wird der nächste Sprung länger, und mit jedem Schritt gerät die Kugel höher. Die Regel ist nicht kaputt. Die Steigung an einem Punkt weiß nur nicht, wie der Boden einen ganzen [[3:Schritt]] weiter aussieht.`,
      goal: {
        ask: 'Finde eine Schrittweite, die die Kugel aus dem Tal wirft.',
        done: 'Das nennt man Divergenz. Auf dieser Kurve liegt die Grenze genau bei 1: Dort springt die Kugel für immer auf gleicher Höhe hin und her.',
      },
    },
    map: {
      title: 'Zwei Regler',
      text: String.raw`Mit zwei Reglern wird aus der Kurve eine Landschaft. Du siehst sie von oben: Jeder Ring verbindet Stellen mit gleichem Verlust, der tiefste Punkt liegt in der Mitte.

Jetzt gibt es zwei Steigungen, eine entlang $a$ und eine entlang $b$. Zusammen bilden sie den [[2:Gradienten]], einen Pfeil dorthin, wo der Boden am schnellsten ansteigt. Der [[1:Punkt]] geht in die Gegenrichtung, quer über die Ringe. Jeder Regler folgt der alten Regel mit seiner eigenen Steigung:

$$\hl{1}{a} \leftarrow \hl{1}{a} - \hl{3}{\eta}\,\hl{2}{L'_a} \qquad \hl{1}{b} \leftarrow \hl{1}{b} - \hl{3}{\eta}\,\hl{2}{L'_b}$$`,
      goal: {
        ask: 'Finde einen Start, von dem aus der Weg gerade verläuft, ohne Zickzack.',
        done: 'Auf der Achse der Rinne ist eine der beiden Steigungen null. Von fast überall sonst weist der steilste Weg nach unten am tiefsten Punkt vorbei, und der Punkt prallt zwischen den Wänden hin und her.',
      },
    },
    valleys: {
      title: 'Ein Tal, aber das falsche',
      text: String.raw`Zurück in die Gegend aus dem Nebel, jetzt bei klarer Sicht. Diese Landschaft hat zwei Täler, und unten in beiden ist die [[2:Steigung]] null. Ein [[3:Schritt]] ist Schrittweite mal Steigung, also ist dort auch er null. Die Kugel bleibt für immer liegen und erfährt nie, dass es hinter dem Hügel eine tiefere Stelle gibt.

Der Start entscheidet, wo sie endet. Darum trainiert man ein Modell mehrmals von verschiedenen Stellen aus und macht anfangs größere Schritte: Sie tragen die Kugel über kleine Mulden hinweg.`,
      goal: {
        ask: 'Lass die Kugel so los, dass sie im tiefsten Tal ankommt.',
        done: 'Die Grenze verläuft über den Gipfel des Hügels. Verschiebst du den Start auch nur um Haaresbreite darüber, ist das Ende ein anderes.',
      },
    },
  },
  limits: 'Ein echtes Modell hat Millionen oder Milliarden Regler, und kein Bild kann das zeigen. Geschlossene Mulden sind dort seltener, häufiger bremsen lange flache Strecken und Sattelpunkte. Außerdem misst man die Steigung an einer zufälligen Handvoll Beispiele statt an allen, deshalb zittert ein echter Weg.',
  uses: 'Ein Sprachmodell rät das nächste Wort, liegt daneben, und jeder seiner Milliarden Regler bewegt sich ein wenig gegen seine eigene Steigung. Dann kommt das nächste Stück Text.',
  keep: 'Jeder Regler bewegt sich gegen seine eigene Steigung, und je steiler sie ist, desto weiter rückt er.',
  next: { title: 'Das Neuron', why: 'Was diese Regler sind und warum ein Modell so viele davon braucht.' },
  words,
}

export default text

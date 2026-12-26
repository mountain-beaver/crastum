// German texts of packs/lessons/gradient-descent.json: by task id, version, option key and misconception tag.
import type { PackText } from '../types'

const text: PackText = {
  rev: 1,
  title: 'Gradientenabstieg',
  tasks: {
    'one-step': {
      title: 'Ein Schritt bergab',
      versions: [
        {
          prompt: 'Ein Regler steht bei w = 2. Die Steigung des Verlusts ist dort −3, die Schrittweite ist 0,1. Wo steht der Regler nach einem Schritt des Gradientenabstiegs?',
          hint: 'Die neue Stelle ist die alte Stelle minus Schrittweite mal Steigung. Achte auf das Vorzeichen der Steigung.',
          repairs: {
            uphill: 'Das ist ein Schritt den Hang hinauf. Die Regel zieht Schrittweite mal Steigung ab, hier geht der Regler also nach rechts.',
            'whole-slope': 'Hier wurde die ganze Steigung abgezogen. Multipliziere sie zuerst mit der Schrittweite und zieh erst dann ab.',
            'step-only': 'Das ist die Länge des Schritts. Gefragt ist, wo der Regler steht, also geh von seiner alten Stelle aus.',
          },
        },
        {
          prompt: 'Ein Regler steht bei w = 5. Die Steigung des Verlusts ist dort 4, die Schrittweite ist 0,2. Wo steht der Regler nach einem Schritt des Gradientenabstiegs?',
          hint: 'Die neue Stelle ist die alte Stelle minus Schrittweite mal Steigung. Achte auf das Vorzeichen der Steigung.',
          repairs: {
            uphill: 'Das ist ein Schritt den Hang hinauf. Die Regel zieht Schrittweite mal Steigung ab, hier geht der Regler also nach links.',
            'whole-slope': 'Hier wurde die ganze Steigung abgezogen. Multipliziere sie zuerst mit der Schrittweite und zieh erst dann ab.',
            'step-only': 'Das ist die Länge des Schritts. Gefragt ist, wo der Regler steht, also geh von seiner alten Stelle aus.',
          },
        },
        {
          prompt: 'Ein Regler steht bei w = −1. Die Steigung des Verlusts ist dort −6, die Schrittweite ist 0,5. Wo steht der Regler nach einem Schritt des Gradientenabstiegs?',
          hint: 'Die neue Stelle ist die alte Stelle minus Schrittweite mal Steigung. Achte auf das Vorzeichen der Steigung.',
          repairs: {
            uphill: 'Das ist ein Schritt den Hang hinauf. Die Regel zieht Schrittweite mal Steigung ab, hier geht der Regler also nach rechts.',
            'whole-slope': 'Hier wurde die ganze Steigung abgezogen. Multipliziere sie zuerst mit der Schrittweite und zieh erst dann ab.',
            'step-only': 'Das ist die Länge des Schritts. Gefragt ist, wo der Regler steht, also geh von seiner alten Stelle aus.',
          },
        },
        {
          prompt: 'Ein Regler steht bei w = −2. Die Steigung des Verlusts ist dort 5, die Schrittweite ist 0,1. Wo steht der Regler nach einem Schritt des Gradientenabstiegs?',
          hint: 'Die neue Stelle ist die alte Stelle minus Schrittweite mal Steigung. Achte auf das Vorzeichen der Steigung.',
          repairs: {
            uphill: 'Das ist ein Schritt den Hang hinauf. Die Regel zieht Schrittweite mal Steigung ab, hier geht der Regler also nach links.',
            'whole-slope': 'Hier wurde die ganze Steigung abgezogen. Multipliziere sie zuerst mit der Schrittweite und zieh erst dann ab.',
            'step-only': 'Das ist die Länge des Schritts. Gefragt ist, wo der Regler steht, also geh von seiner alten Stelle aus.',
          },
        },
      ],
    },
    'step-size': {
      title: 'Was die Schrittweite bewirkt',
      versions: [
        {
          prompt: 'Bei dieser Verlustkurve ist die Steigung an jeder Stelle 4w, der tiefste Punkt liegt also bei w = 0. Der Regler startet bei w = 1, die Schrittweite ist 0,4. Was macht er Schritt für Schritt?',
          hint: 'Mach einen Schritt von Hand. Vergleiche dann die neue Stelle mit der alten: Auf welcher Seite der Null liegt sie, und ist sie näher dran?',
          options: {
            creep: 'Er kommt von einer Seite näher und überquert den tiefsten Punkt nie',
            bounce: 'Er springt jedes Mal über den tiefsten Punkt und kommt trotzdem näher',
            escape: 'Er springt jedes Mal über den tiefsten Punkt und entfernt sich weiter',
            land: 'Er landet in einem Schritt auf dem tiefsten Punkt und bleibt dort',
          },
          repairs: {
            creeps: 'Ein Schritt ergibt 1 − 0,4 · 4 = −0,6. Das Vorzeichen hat gewechselt, der Regler ist also schon auf der anderen Seite.',
            escapes: 'Er überquert den tiefsten Punkt tatsächlich, aber sieh dir den Abstand an: Er war 1 und ist jetzt 0,6. Der nächste ist 0,36.',
            lands: 'Um sofort zu landen, müsste Schrittweite mal Steigung genau 1 sein. Hier ist es 0,4 · 4 = 1,6, also zu weit.',
          },
        },
        {
          prompt: 'Bei dieser Verlustkurve ist die Steigung an jeder Stelle 4w, der tiefste Punkt liegt also bei w = 0. Der Regler startet bei w = 1, die Schrittweite ist 0,1. Was macht er Schritt für Schritt?',
          hint: 'Mach einen Schritt von Hand. Vergleiche dann die neue Stelle mit der alten: Auf welcher Seite der Null liegt sie, und ist sie näher dran?',
          options: {
            creep: 'Er kommt von einer Seite näher und überquert den tiefsten Punkt nie',
            bounce: 'Er springt jedes Mal über den tiefsten Punkt und kommt trotzdem näher',
            escape: 'Er springt jedes Mal über den tiefsten Punkt und entfernt sich weiter',
            land: 'Er landet in einem Schritt auf dem tiefsten Punkt und bleibt dort',
          },
          repairs: {
            bounces: 'Ein Schritt ergibt 1 − 0,1 · 4 = 0,6. Das Vorzeichen ist gleich geblieben, der tiefste Punkt wurde also nicht überquert.',
            escapes: 'Ein Schritt ergibt 1 − 0,1 · 4 = 0,6. Das ist näher an null, und auf derselben Seite.',
            lands: 'Um sofort zu landen, müsste Schrittweite mal Steigung genau 1 sein. Hier sind es nur 0,4.',
          },
        },
        {
          prompt: 'Bei dieser Verlustkurve ist die Steigung an jeder Stelle 4w, der tiefste Punkt liegt also bei w = 0. Der Regler startet bei w = 1, die Schrittweite ist 0,6. Was macht er Schritt für Schritt?',
          hint: 'Mach einen Schritt von Hand. Vergleiche dann die neue Stelle mit der alten: Auf welcher Seite der Null liegt sie, und ist sie näher dran?',
          options: {
            creep: 'Er kommt von einer Seite näher und überquert den tiefsten Punkt nie',
            bounce: 'Er springt jedes Mal über den tiefsten Punkt und kommt trotzdem näher',
            escape: 'Er springt jedes Mal über den tiefsten Punkt und entfernt sich weiter',
            land: 'Er landet in einem Schritt auf dem tiefsten Punkt und bleibt dort',
          },
          repairs: {
            creeps: 'Ein Schritt ergibt 1 − 0,6 · 4 = −1,4. Das Vorzeichen hat gewechselt, der tiefste Punkt wurde also überquert.',
            bounces: 'Er überquert den tiefsten Punkt tatsächlich, aber aus dem Abstand 1 ist 1,4 geworden. Dort ist die Steigung größer, also wird der nächste Sprung länger.',
            lands: 'Um sofort zu landen, müsste Schrittweite mal Steigung genau 1 sein. Hier ist es 0,6 · 4 = 2,4, viel zu viel.',
          },
        },
        {
          prompt: 'Bei dieser Verlustkurve ist die Steigung an jeder Stelle 4w, der tiefste Punkt liegt also bei w = 0. Der Regler startet bei w = 1, die Schrittweite ist 0,25. Was macht er Schritt für Schritt?',
          hint: 'Mach einen Schritt von Hand. Vergleiche dann die neue Stelle mit der alten: Auf welcher Seite der Null liegt sie, und ist sie näher dran?',
          options: {
            creep: 'Er kommt von einer Seite näher und überquert den tiefsten Punkt nie',
            bounce: 'Er springt jedes Mal über den tiefsten Punkt und kommt trotzdem näher',
            escape: 'Er springt jedes Mal über den tiefsten Punkt und entfernt sich weiter',
            land: 'Er landet in einem Schritt auf dem tiefsten Punkt und bleibt dort',
          },
          repairs: {
            creeps: 'Ein Schritt ergibt 1 − 0,25 · 4 = 0. Es bleibt nichts mehr, woran er herankriechen könnte.',
            bounces: 'Ein Schritt ergibt 1 − 0,25 · 4 = 0. Der Regler bleibt am tiefsten Punkt stehen und überquert ihn nicht.',
            escapes: 'Ein Schritt ergibt 1 − 0,25 · 4 = 0. Am tiefsten Punkt ist die Steigung 0, also ist auch der nächste Schritt 0.',
          },
        },
      ],
    },
    'one-jump': {
      title: 'In einem Schritt nach unten',
      versions: [
        {
          prompt: 'Eine andere Verlustkurve: Ihre Steigung ist an jeder Stelle 5w. Der Regler steht bei w = 3. Welche Schrittweite bringt ihn in genau einem Schritt zum tiefsten Punkt, w = 0?',
          hint: 'Der Schritt muss die ganze Strecke bis zum tiefsten Punkt abdecken. Berechne die Steigung dort, wo der Regler steht, und überlege, womit sie multipliziert werden muss.',
          repairs: {
            'copied-model': '0,5 war richtig für die Kurve im Modell, deren Steigung 2w ist. Diese Kurve ist steiler: Die Steigung an dieser Stelle ist 15.',
            'slope-factor': 'Die Steigung ist hier nicht 5, sondern 5 · 3 = 15. Schrittweite mal 15 muss 3 ergeben.',
          },
        },
        {
          prompt: 'Eine andere Verlustkurve: Ihre Steigung ist an jeder Stelle 4w. Der Regler steht bei w = 6. Welche Schrittweite bringt ihn in genau einem Schritt zum tiefsten Punkt, w = 0?',
          hint: 'Der Schritt muss die ganze Strecke bis zum tiefsten Punkt abdecken. Berechne die Steigung dort, wo der Regler steht, und überlege, womit sie multipliziert werden muss.',
          repairs: {
            'copied-model': '0,5 war richtig für die Kurve im Modell, deren Steigung 2w ist. Diese Kurve ist steiler: Die Steigung an dieser Stelle ist 24.',
            'slope-factor': 'Die Steigung ist hier nicht 4, sondern 4 · 6 = 24. Schrittweite mal 24 muss 6 ergeben.',
          },
        },
        {
          prompt: 'Eine andere Verlustkurve: Ihre Steigung ist an jeder Stelle 10w. Der Regler steht bei w = 2. Welche Schrittweite bringt ihn in genau einem Schritt zum tiefsten Punkt, w = 0?',
          hint: 'Der Schritt muss die ganze Strecke bis zum tiefsten Punkt abdecken. Berechne die Steigung dort, wo der Regler steht, und überlege, womit sie multipliziert werden muss.',
          repairs: {
            'copied-model': '0,5 war richtig für die Kurve im Modell, deren Steigung 2w ist. Diese Kurve ist steiler: Die Steigung an dieser Stelle ist 20.',
            'slope-factor': 'Die Steigung ist hier nicht 10, sondern 10 · 2 = 20. Schrittweite mal 20 muss 2 ergeben.',
          },
        },
        {
          prompt: 'Eine andere Verlustkurve: Ihre Steigung ist an jeder Stelle 8w. Der Regler steht bei w = 2. Welche Schrittweite bringt ihn in genau einem Schritt zum tiefsten Punkt, w = 0?',
          hint: 'Der Schritt muss die ganze Strecke bis zum tiefsten Punkt abdecken. Berechne die Steigung dort, wo der Regler steht, und überlege, womit sie multipliziert werden muss.',
          repairs: {
            'copied-model': '0,5 war richtig für die Kurve im Modell, deren Steigung 2w ist. Diese Kurve ist steiler: Die Steigung an dieser Stelle ist 16.',
            'slope-factor': 'Die Steigung ist hier nicht 8, sondern 8 · 2 = 16. Schrittweite mal 16 muss 2 ergeben.',
          },
        },
      ],
    },
    'two-knobs': {
      title: 'Finde den Fehler',
      versions: [
        {
          prompt: 'Ein Schritt mit zwei Reglern. Jetzt ist a = 4 und b = 1. Die Steigung entlang a ist 2, entlang b ist sie −6, die Schrittweite ist 0,5. Welche Zeile dieser Rechnung ist als erste falsch?\n1. Der Schritt für a: 0,5 · 2 = 1\n2. Neues a: 4 − 1 = 3\n3. Der Schritt für b: 0,5 · (−6) = −3\n4. Neues b: 1 − 3 = −2',
          hint: 'Prüfe jede Zeile an der Regel: Jeder Regler hat seine eigene Steigung, und der Schritt wird abgezogen.',
          options: {
            '1': 'Zeile 1',
            '2': 'Zeile 2',
            '3': 'Zeile 3',
            '4': 'Zeile 4',
          },
          repairs: {
            'line-1': 'Zeile 1 stimmt: Schrittweite 0,5 mal die Steigung entlang a, und die ist 2.',
            'line-2': 'Zeile 2 stimmt: Der Schritt wird abgezogen, 4 − 1 = 3.',
            'line-3': 'Zeile 3 stimmt: Die Steigung entlang b ist negativ, also ist auch der Schritt −3. Sieh dir nun an, was damit gemacht wird.',
          },
        },
        {
          prompt: 'Ein Schritt mit zwei Reglern. Jetzt ist a = 3 und b = 2. Die Steigung entlang a ist 4, entlang b ist sie −2, die Schrittweite ist 0,5. Welche Zeile dieser Rechnung ist als erste falsch?\n1. Der Schritt für a: 0,5 · 4 = 2\n2. Neues a: 3 − 2 = 1\n3. Der Schritt für b: 0,5 · 4 = 2\n4. Neues b: 2 − 2 = 0',
          hint: 'Prüfe jede Zeile an der Regel: Jeder Regler hat seine eigene Steigung, und der Schritt wird abgezogen.',
          options: {
            '1': 'Zeile 1',
            '2': 'Zeile 2',
            '3': 'Zeile 3',
            '4': 'Zeile 4',
          },
          repairs: {
            'line-1': 'Zeile 1 stimmt: Schrittweite 0,5 mal die Steigung entlang a, und die ist 4.',
            'line-2': 'Zeile 2 stimmt: Der Schritt wird abgezogen, 3 − 2 = 1.',
            'line-4': 'Zeile 4 wiederholt nur einen früheren Fehler: Der abgezogene Schritt war schon falsch. Welche Steigung wurde dafür benutzt?',
          },
        },
        {
          prompt: 'Ein Schritt mit zwei Reglern. Jetzt ist a = 6 und b = 5. Die Steigung entlang a ist 2, entlang b ist sie 4, die Schrittweite ist 0,5. Welche Zeile dieser Rechnung ist als erste falsch?\n1. Der Schritt für a: 0,5 · 2 = 1\n2. Neues a: 6 + 1 = 7\n3. Der Schritt für b: 0,5 · 4 = 2\n4. Neues b: 5 − 2 = 3',
          hint: 'Prüfe jede Zeile an der Regel: Jeder Regler hat seine eigene Steigung, und der Schritt wird abgezogen.',
          options: {
            '1': 'Zeile 1',
            '2': 'Zeile 2',
            '3': 'Zeile 3',
            '4': 'Zeile 4',
          },
          repairs: {
            'line-1': 'Zeile 1 stimmt: Schrittweite 0,5 mal die Steigung entlang a, und die ist 2.',
            'line-3': 'Zeile 3 stimmt: b hat seine eigene Steigung, 4, und 0,5 · 4 = 2.',
            'line-4': 'Zeile 4 stimmt: Der Schritt wird abgezogen, 5 − 2 = 3.',
          },
        },
        {
          prompt: 'Ein Schritt mit zwei Reglern. Jetzt ist a = 5 und b = 3. Die Steigung entlang a ist 6, entlang b ist sie 2, die Schrittweite ist 0,5. Welche Zeile dieser Rechnung ist als erste falsch?\n1. Der Schritt für a: 6 − 0,5 = 5,5\n2. Neues a: 5 − 5,5 = −0,5\n3. Der Schritt für b: 0,5 · 2 = 1\n4. Neues b: 3 − 1 = 2',
          hint: 'Prüfe jede Zeile an der Regel: Jeder Regler hat seine eigene Steigung, und der Schritt wird abgezogen.',
          options: {
            '1': 'Zeile 1',
            '2': 'Zeile 2',
            '3': 'Zeile 3',
            '4': 'Zeile 4',
          },
          repairs: {
            'line-2': 'Zeile 2 zieht den Schritt ab, wie es sein soll. Falsch war schon vorher der Schritt selbst.',
            'line-3': 'Zeile 3 stimmt: Schrittweite 0,5 mal die Steigung entlang b, und die ist 2.',
            'line-4': 'Zeile 4 stimmt: Der Schritt wird abgezogen, 3 − 1 = 2.',
          },
        },
      ],
    },
    stuck: {
      title: 'Warum es nicht weitergeht',
      versions: [
        {
          prompt: 'Dasselbe Modell wurde zweimal von verschiedenen Startpunkten aus trainiert. Lauf A blieb bei einem Verlust von 0,9 stehen, Lauf B bei 0,2. In beiden ist die Steigung jetzt 0. Warum helfen Lauf A auch tausend weitere Schritte nicht?',
          hint: 'Überleg, woraus ein Schritt besteht, wenn die Steigung null ist.',
          options: {
            small: 'Die Schrittweite war zu klein, um dorthin zu gelangen',
            best: '0,9 ist der kleinste Verlust, den dieses Modell haben kann',
            zero: 'Jeder Schritt ist die Schrittweite mal 0',
            worn: 'Die Schrittweite verbraucht sich nach vielen Schritten',
          },
          repairs: {
            small: 'Eine kleine Schrittweite macht den Weg länger, aber dann wäre die Steigung noch nicht 0. Lauf A ist schon angekommen, nur in einem anderen Tal.',
            best: 'Lauf B ist dasselbe Modell und hat 0,2 erreicht. Es gibt also eine tiefere Stelle, Lauf A sieht sie nur nicht.',
            worn: 'In dieser Regel ist die Schrittweite eine Zahl, die du wählst, und sie nutzt sich nicht ab. Null geworden ist der andere Faktor.',
          },
        },
        {
          prompt: 'Ein Lauf ist bei einem Verlust von 1,4 stehen geblieben, die Steigung dort ist 0. Du weißt, dass dieses Modell 0,3 erreichen kann. Was kann das Ergebnis ändern?',
          hint: 'Frag bei jeder Möglichkeit: Verschafft sie dem Regler einen Schritt, der nicht null ist?',
          options: {
            more: 'Noch viele Schritte von der jetzigen Stelle aus',
            restart: 'Ein neuer Start an einer anderen Stelle',
            tiny: 'Eine kleinere Schrittweite an der jetzigen Stelle',
            nothing: 'Nichts: Eine Steigung von 0 heißt kleinster Verlust',
          },
          repairs: {
            more: 'Jeder dieser Schritte ist die Schrittweite mal 0. Tausend Nullen sind immer noch null.',
            tiny: 'Eine kleinere Schrittweite mal eine Steigung von 0 ist immer noch 0. Der Regler bewegt sich nicht.',
            nothing: 'Eine Steigung von 0 sagt, dass der Boden hier flach ist. Über weiter entfernte Stellen sagt sie nichts.',
          },
        },
        {
          prompt: 'Der Regler startet genau auf der glatten Kuppe eines Hügels zwischen zwei Tälern. Das linke Tal ist tiefer. Was macht der Gradientenabstieg?',
          hint: 'Die Regel schaut nur auf die Steigung unter dem Regler. Wie groß ist sie ganz oben?',
          options: {
            deep: 'Er geht nach links, ins tiefere Tal',
            near: 'Er geht in das näher gelegene Tal',
            random: 'Er wählt zufällig eine der Seiten',
            stays: 'Er bleibt oben auf der Kuppe',
          },
          repairs: {
            deep: 'Die Regel weiß nicht, dass es ein tieferes Tal gibt. Sie kennt die Steigung hier, und die ist 0.',
            near: 'Um das nähere Tal zu wählen, müsste man beide sehen. Die Regel kennt nur die Steigung hier, und die ist 0.',
            random: 'In der Regel steckt nichts Zufälliges: alte Stelle minus Schrittweite mal Steigung. Bei einer Steigung von 0 bleibt die Stelle gleich.',
          },
        },
      ],
    },
    plateau: {
      title: 'Ein langes Plateau',
      versions: [
        {
          prompt: 'Auf einem weiten Plateau ist die Steigung überall 0,002, und die Schrittweite ist 0,5. Bergab ist der Rand des Plateaus 3 entfernt. Wie viele Schritte braucht der Gradientenabstieg bis dorthin?',
          hint: 'Finde zuerst heraus, wie weit ein Schritt den Regler bewegt. Sieh dann, wie viele solcher Schritte in die Strecke passen.',
          repairs: {
            'slope-forgotten': 'Das würde stimmen, wenn jeder Schritt 0,5 lang wäre. Der Schritt wird aber auch mit der Steigung multipliziert, und die ist hier winzig.',
            'size-forgotten': 'Das würde stimmen, wenn jeder Schritt 0,002 lang wäre. Die Steigung wird noch mit der Schrittweite multipliziert: Ein Schritt ist 0,001.',
          },
        },
        {
          prompt: 'Auf einem weiten Plateau ist die Steigung überall 0,001, und die Schrittweite ist 0,1. Bergab ist der Rand des Plateaus 5 entfernt. Wie viele Schritte braucht der Gradientenabstieg bis dorthin?',
          hint: 'Finde zuerst heraus, wie weit ein Schritt den Regler bewegt. Sieh dann, wie viele solcher Schritte in die Strecke passen.',
          repairs: {
            'slope-forgotten': 'Das würde stimmen, wenn jeder Schritt 0,1 lang wäre. Der Schritt wird aber auch mit der Steigung multipliziert, und die ist hier winzig.',
            'size-forgotten': 'Das würde stimmen, wenn jeder Schritt 0,001 lang wäre. Die Steigung wird noch mit der Schrittweite multipliziert: Ein Schritt ist 0,0001.',
          },
        },
        {
          prompt: 'Auf einem weiten Plateau ist die Steigung überall 0,01, und die Schrittweite ist 0,2. Bergab ist der Rand des Plateaus 4 entfernt. Wie viele Schritte braucht der Gradientenabstieg bis dorthin?',
          hint: 'Finde zuerst heraus, wie weit ein Schritt den Regler bewegt. Sieh dann, wie viele solcher Schritte in die Strecke passen.',
          repairs: {
            'slope-forgotten': 'Das würde stimmen, wenn jeder Schritt 0,2 lang wäre. Der Schritt wird aber auch mit der Steigung multipliziert, und die ist hier winzig.',
            'size-forgotten': 'Das würde stimmen, wenn jeder Schritt 0,01 lang wäre. Die Steigung wird noch mit der Schrittweite multipliziert: Ein Schritt ist 0,002.',
          },
        },
        {
          prompt: 'Auf einem weiten Plateau ist die Steigung überall 0,004, und die Schrittweite ist 0,5. Bergab ist der Rand des Plateaus 1 entfernt. Wie viele Schritte braucht der Gradientenabstieg bis dorthin?',
          hint: 'Finde zuerst heraus, wie weit ein Schritt den Regler bewegt. Sieh dann, wie viele solcher Schritte in die Strecke passen.',
          repairs: {
            'slope-forgotten': 'Das würde stimmen, wenn jeder Schritt 0,5 lang wäre. Der Schritt wird aber auch mit der Steigung multipliziert, und die ist hier winzig.',
            'size-forgotten': 'Das würde stimmen, wenn jeder Schritt 0,004 lang wäre. Die Steigung wird noch mit der Schrittweite multipliziert: Ein Schritt ist 0,002.',
          },
        },
      ],
    },
  },
}

export default text

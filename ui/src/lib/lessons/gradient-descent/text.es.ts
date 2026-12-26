import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import type { Words } from './words'
import { es } from './words.es'

const text: LessonText<Section, Reply, Words> = {
  lead: 'Cómo encuentra una máquina el fondo sin verlo.',
  predict: {
    title: 'En la niebla',
    text: 'Estás en una ladera en medio de una niebla espesa. Notas el suelo bajo los pies y no ves nada más allá de unos pasos. Quieres llegar al punto más bajo de toda la zona. A tu derecha el terreno baja.\n\n¿Dónde está ese punto más bajo?',
    options: { left: 'A la izquierda', right: 'A la derecha', unknown: 'Desde aquí no se puede saber' },
    replies: {
      right: 'La niebla se ha ido. Hay un valle a la derecha, pero el más hondo estaba a la izquierda, detrás de la colina. La pendiente bajo tus pies fue sincera sobre el siguiente paso. Sobre la zona entera no dijo nada.',
      left: 'Está a la izquierda, detrás de la colina. Pero el suelo no te lo decía: tiraba de ti hacia la derecha. La pendiente bajo los pies es sincera sobre el siguiente paso y no dice nada de la zona entera.',
      unknown: 'Nadie podría saberlo. La pendiente bajo los pies es sincera sobre el siguiente paso y no dice nada de la zona entera. Bajando hacia la derecha, te habrías perdido el valle más hondo.',
    },
  },
  sections: {
    rule: {
      title: 'Un paso contra la pendiente',
      text: String.raw`Así aprenden casi todas las redes neuronales. Imagina un modelo con un solo [[1:dial]] $\hl{1}{w}$. La bola indica en qué posición está y la altura indica la **pérdida**: lo mal que hace su trabajo el modelo. Queremos llegar abajo.

La máquina no ve la curva. Solo conoce la [[2:pendiente]] del sitio donde está. Si es positiva, la curva sube hacia la derecha, así que toca ir a la izquierda. Si es negativa, a la derecha. Por eso la pendiente se resta:

$$\hl{1}{w} \leftarrow \hl{1}{w} - \hl{3}{\eta} \cdot \hl{2}{L'(w)}$$

El [[3:tamaño del paso]] $\hl{3}{\eta}$ (se lee «eta») lo eliges tú.`,
      goal: {
        ask: 'Pon la bola en cualquiera de las laderas y da pasos hasta que se asiente en el fondo.',
        done: 'No has cambiado la regla, y aun así los pasos se han ido acortando solos. Cerca del fondo la pendiente es casi cero, y el paso también.',
      },
    },
    size: {
      title: 'Demasiado pequeño, demasiado grande',
      text: String.raw`La regla no cambia, y el [[3:tamaño del paso]] lo decide todo. Si es diminuto, la bola avanza a rastras y lo pagas en tiempo. Si es mayor, llega en pocos pasos. Si es aún mayor, sobrevuela el fondo y cae en la ladera de enfrente.

Esta es la trampa. Si esa ladera es más empinada, su [[2:pendiente]] es mayor, el salto siguiente es más largo y la bola sube cada vez más. La regla no está rota: la pendiente en un punto no sabe cómo es el terreno a un [[3:paso]] entero de distancia.`,
      goal: {
        ask: 'Encuentra un tamaño del paso que saque la bola del valle.',
        done: 'Esto se llama divergencia. En esta curva la frontera es exactamente 1: ahí la bola salta de un lado a otro para siempre a la misma altura.',
      },
    },
    map: {
      title: 'Dos diales',
      text: String.raw`Con dos diales, la curva se convierte en un paisaje. Lo miras desde arriba: cada anillo une lugares con la misma pérdida, y el fondo está en el centro.

Ahora hay dos pendientes, una según $a$ y otra según $b$. Juntas forman el [[2:gradiente]], una flecha que apunta hacia donde el terreno sube más deprisa. El [[1:punto]] va en sentido contrario, atravesando los anillos. Cada dial sigue la regla de antes con su propia pendiente:

$$\hl{1}{a} \leftarrow \hl{1}{a} - \hl{3}{\eta}\,\hl{2}{L'_a} \qquad \hl{1}{b} \leftarrow \hl{1}{b} - \hl{3}{\eta}\,\hl{2}{L'_b}$$`,
      goal: {
        ask: 'Busca un punto de partida desde el que el camino vaya recto, sin zigzag.',
        done: 'En el eje del barranco una de las dos pendientes es cero. Desde casi cualquier otro sitio, la bajada más empinada no apunta al fondo, y el punto rebota entre las paredes.',
      },
    },
    valleys: {
      title: 'Un fondo, pero no el bueno',
      text: String.raw`Volvamos al paisaje de la niebla, ahora despejado. Tiene dos fondos, y en los dos la [[2:pendiente]] es cero. Un [[3:paso]] es el tamaño del paso por la pendiente, así que allí también es cero. La bola se queda quieta para siempre y nunca se entera de que detrás de la colina hay un lugar más bajo.

El punto de partida decide dónde acaba. Por eso un modelo se entrena varias veces desde sitios distintos, y al principio se dan pasos más largos: llevan la bola por encima de los hoyos pequeños.`,
      goal: {
        ask: 'Suelta la bola de modo que acabe en el valle más hondo.',
        done: 'La frontera pasa por la cima de la colina. Mueve el punto de partida un pelo al otro lado y el final será distinto.',
      },
    },
  },
  limits: 'Un modelo real tiene millones o miles de millones de diales, y ningún dibujo puede mostrarlo. Allí los hoyos cerrados son raros; estorban más a menudo los largos tramos llanos y los puntos de silla. Además, la pendiente se mide con un puñado de ejemplos al azar, no con todos, así que el camino real tiembla.',
  uses: 'Un modelo de lenguaje intenta adivinar la siguiente palabra, falla, y cada uno de sus miles de millones de diales se mueve un poco contra su propia pendiente. Luego llega el siguiente fragmento de texto.',
  keep: 'Cada dial se mueve contra su propia pendiente, y cuanto más empinada es, más largo es el movimiento.',
  next: { title: 'La neurona', why: 'Qué son estos diales y por qué un modelo necesita tantos.' },
  words: es,
}

export default text

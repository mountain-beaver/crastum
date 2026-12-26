import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import type { Words } from './words'
import { es } from './words.es'

const text: LessonText<Section, Reply, Words> = {
  lead: '¿A qué velocidad va en un instante exacto?',
  predict: {
    title: 'Lo que marca el velocímetro',
    text: String.raw`Un tren sale de la estación. Al cabo de $t$ segundos ha recorrido $t^2$ metros. ¿Qué marca su velocímetro justo en el segundo 2?

En un solo instante el tren recorre cero metros en cero segundos, y no hay nada que dividir. Aun así, la aguja señala algún número.

Gira la recta hasta que vaya hacia donde va la curva en ese punto. Lo inclinada que quede será tu apuesta.`,
    commit: 'Esta es mi apuesta',
    replies: {
      close: 'Tu recta: {value} m/s. El velocímetro marca 4. El ojo estima este número sorprendentemente bien. Ahora vamos a aprender a calcularlo.',
      steep: 'Tu recta: {value} m/s. El velocímetro marca 4. Fíjate en cómo está ahora la recta: acompaña a la curva en ese punto, mientras que la tuya la cortaba y se disparaba hacia arriba. Ahora vamos a aprender a calcular este número.',
      flat: 'Tu recta: {value} m/s. El velocímetro marca 4. Fíjate en cómo está ahora la recta: acompaña a la curva en ese punto, mientras que la tuya la cortaba y se quedaba atrás. Ahora vamos a aprender a calcular este número.',
    },
  },
  sections: {
    secant: {
      title: 'Dos puntos en vez de uno',
      text: String.raw`Con un solo punto no sale una velocidad, así que toma dos: el segundo 2 y un momento [[1:$h$ segundos después]]. Entre uno y otro, el tren recorre [[2:unos metros más]]. Sea $f(t) = t^2$ la distancia. Divide esos metros entre ese tiempo y tendrás la velocidad media. En el dibujo es la [[3:pendiente]] de la secante, la recta que pasa por los dos puntos:

$$\hl{3}{\text{pendiente}} = \frac{\hl{2}{f(2+h)-f(2)}}{\hl{1}{h}}$$

La media no dice la verdad sobre el segundo 2, porque el tren no deja de acelerar. Pero cuanto más cerca está el segundo punto, menos tiempo tiene para hacerlo.`,
      goal: {
        ask: 'Acerca el segundo punto hasta que la pendiente baje de 4,1.',
        done: 'La pendiente se va acercando a 4. Pero los puntos no pueden juntarse: por un solo punto puedes trazar la recta que quieras.',
      },
    },
    zoom: {
      title: 'Hacia dónde va',
      text: String.raw`Ahora con letras. Mientras [[1:$h$]] no valga cero, puedes dividir entre ese número y simplificar:

$$\frac{(2+h)^2-4}{\hl{1}{h}} = \frac{4h+h^2}{\hl{1}{h}} = 4+\hl{1}{h}$$

Cuanto menor es [[1:$h$]], más se acerca la [[3:pendiente]] a 4, tanto como quieras. Ese número se llama **derivada** y se escribe $\hl{3}{f'(2)} = 4$.

El dibujo dice lo mismo. Mira el punto con una lupa: la curva se endereza y se confunde con una sola recta, la [[3:tangente]].`,
      goal: {
        ask: 'Amplía hasta que no puedas distinguir la curva de la recta.',
        done: 'Por eso la derivada es tan útil: en un tramo pequeño puedes cambiar cualquier curva suave por una recta, y con las rectas es fácil trabajar.',
      },
    },
    trace: {
      title: 'Una pendiente en cada punto',
      text: String.raw`Hasta ahora el punto estaba quieto. Llévalo a lo largo de una curva y observa la mitad de abajo: allí no se dibuja la altura, sino la [[3:pendiente]] en cada sitio. El resultado es una curva nueva, $\hl{3}{f'(x)}$.

Se lee así. Donde la curva de arriba sube, la de abajo está por encima de cero. Donde baja, por debajo. En lo alto de una colina y en el fondo de un hoyo la [[3:tangente]] es horizontal, y $\hl{3}{f'(x)}$ vale cero. La altura no importa: una meseta alta sigue siendo llana.`,
      goal: {
        ask: 'Lleva el punto a un sitio donde la pendiente sea cero.',
        done: 'Aquí la curva cambia de rumbo. Así se encuentran los puntos más altos y más bajos sin probarlos todos.',
      },
    },
    corner: {
      title: 'Donde no hay tangente',
      text: String.raw`La lupa no siempre ayuda. Toma un pico, $f(x) = |x|$. Con el segundo punto a la derecha la [[3:pendiente]] es 1, y a la izquierda es −1. Por mucho que te acerques, el pico sigue siendo un pico. No sale un único número, así que en ese punto no hay derivada.

Una curva puede ser suave casi en todas partes y aun así tener un sitio como este: una pelota que golpea el suelo, un precio que salta a otra tarifa.`,
      goal: {
        ask: 'Pasa el segundo punto al otro lado del pico y compara las pendientes.',
        done: 'Justo entre −1 y 1 está el 0, pero tampoco sirve: ninguna recta horizontal llega a confundirse con este pico.',
      },
    },
  },
  limits: 'Las medidas reales llegan a saltos, por ejemplo una vez por segundo, y no puedes tomar una h menor que eso. Y si h es diminuta, el error de la medida supera a la propia distancia. En la práctica se toma una h pequeña, pero no la más pequeña posible.',
  uses: 'El velocímetro de un coche hace lo que has hecho tú con el segundo punto: cuenta cuánto ha girado la rueda en un tiempo corto y divide.',
  keep: 'La derivada es la pendiente de una curva en un punto: el número al que tiende la pendiente de la recta por dos puntos cuando estos se acercan.',
  next: { title: 'La regla de la cadena', why: '¿Qué pendiente resulta cuando una cantidad mueve a otra y esta a una tercera?' },
  words: es,
}

export default text

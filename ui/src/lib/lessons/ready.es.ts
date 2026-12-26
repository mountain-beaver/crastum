// The Spanish texts of the seven packs that came before the lesson series: every version of every task.
// Read by translate.ts, loaded only in the Spanish interface.
import type { PackText, VersionText } from './types'

const task = (title: string, ...versions: VersionText[]) => ({ title, versions })

export const READY_ES: Readonly<Record<string, PackText>> = {
  'atlas.sine': {
    rev: 1,
    title: 'El seno y el círculo unitario',
    tasks: {
      'highest-point': task('Encuentra el punto más alto', {
        table: { caption: 'Altura del punto en el círculo unitario para algunos ángulos', columns: ['ángulo (grados)', 'altura (seno)'] },
        prompt: 'Arrastra el punto por el círculo unitario hasta donde su altura sobre el eje horizontal sea máxima.',
        hint: 'La altura del punto es su seno. ¿En qué parte del círculo está el punto más alto?',
        repairs: { 'largest-angle-highest': 'La altura depende de dónde está el punto, no de lo grande que sea el ángulo: en 360 grados el punto vuelve a donde empezó.' },
      }),
      'sine-30': task('El seno de 30 grados', {
        table: { caption: 'Altura del punto en cada cuarto de vuelta', columns: ['ángulo (grados)', 'altura (seno)'] },
        prompt: 'El punto está en 30 grados. ¿Cuál es su altura, sin 30°?',
        hint: 'En el triángulo rectángulo bajo el punto, el lado opuesto al ángulo de 30 grados mide la mitad del radio.',
        repairs: { 'cosine-for-sine': 'El seno es la altura vertical del punto. La distancia horizontal desde el centro es el coseno.' },
      }),
      'sign-210': task('El signo bajo el eje', {
        prompt: 'En 210 grados el punto queda por debajo del eje horizontal, a la izquierda. ¿Qué signo tiene sin 210°?',
        hint: 'El seno es una altura. ¿Qué signo tiene una altura por debajo del eje horizontal?',
        options: { pos: 'Positivo', neg: 'Negativo', zero: 'Cero' },
        repairs: { 'quadrant-sign': 'Por debajo del eje horizontal toda altura es negativa, esté el punto en el lado que esté.' },
      }),
      'sine-210': task('El seno de 210 grados', {
        prompt: '¿Cuánto vale sin 210°?',
        hint: '210 grados son 30 grados más que media vuelta: la altura tiene el tamaño de sin 30° y el signo de la mitad inferior.',
        repairs: { 'quadrant-sign': 'El tamaño está bien, pero el punto está por debajo del eje horizontal, así que su altura es negativa.' },
      }),
      'same-sine': task('Ángulos con la misma altura', {
        prompt: 'Marca todos los ángulos cuyo seno es igual a sin 30°.',
        hint: 'Refleja el punto de 30 grados respecto al eje vertical y suma vueltas completas.',
        repairs: { 'reflect-across-horizontal-axis': 'Reflejar respecto al eje horizontal cambia el signo de la altura. Reflejar respecto al eje vertical (180° menos el ángulo) la conserva.' },
      }),
      'full-turn': task('Tras una vuelta completa', {
        prompt: '¿Verdadero o falso? sin 360° es igual a sin 0°.',
        hint: '¿Dónde está el punto tras una vuelta completa?',
        repairs: { 'largest-angle-highest': 'Tras una vuelta completa el punto vuelve a donde empezó, así que su altura es la misma.' },
      }),
    },
  },
  'atlas.slope': {
    rev: 2,
    title: 'Pendiente de una recta',
    tasks: {
      'rise-over-run': task('La pendiente con dos puntos', {
        // Only revision 1 has the table: a session begun with it still shows it.
        table: { caption: 'Dos puntos de la recta', columns: ['x', 'y'] },
        prompt: 'Una recta pasa por (1, 2) y (3, 6). ¿Cuál es su pendiente?',
        hint: 'La pendiente es cuánto cambia y por cada unidad que cambia x.',
        repairs: { 'run-over-rise': 'La pendiente es el cambio en y dividido entre el cambio en x, no al revés.' },
      }, { prompt: 'Una recta pasa por (1, 3) y (3, 11). ¿Cuál es su pendiente?', hint: 'La pendiente es cuánto cambia y por cada unidad que cambia x.', repairs: { 'run-over-rise': 'La pendiente es el cambio en y dividido entre el cambio en x, no al revés.' } }, { prompt: 'Una recta pasa por (2, 4) y (5, 19). ¿Cuál es su pendiente?', hint: 'La pendiente es cuánto cambia y por cada unidad que cambia x.', repairs: { 'run-over-rise': 'La pendiente es el cambio en y dividido entre el cambio en x, no al revés.' } }),
      'set-line': task('Coloca una recta', {
        table: { caption: 'Puntos de la recta inicial y = 0', columns: ['x', 'y'] },
        prompt: 'Coloca la recta y = 2x + 1.',
        hint: 'En y = mx + b, m es la pendiente y b indica dónde corta la recta al eje y.',
        repairs: { 'slope-intercept-swap': 'El número que multiplica a x es la pendiente; el número que se suma aparte indica dónde corta la recta al eje y.' },
      }, { prompt: 'Coloca la recta y = −x + 2.', hint: 'En y = mx + b, m es la pendiente y b indica dónde corta la recta al eje y.', repairs: { 'slope-intercept-swap': 'El número que multiplica a x es la pendiente; el número que se suma aparte indica dónde corta la recta al eje y.' } }, { prompt: 'Coloca la recta y = 3x − 2.', hint: 'En y = mx + b, m es la pendiente y b indica dónde corta la recta al eje y.', repairs: { 'slope-intercept-swap': 'El número que multiplica a x es la pendiente; el número que se suma aparte indica dónde corta la recta al eje y.' } }),
      'fastest-rise': task('Compara pendientes', {
        prompt: '¿Qué recta sube más rápido de izquierda a derecha?',
        hint: 'Compara los números que multiplican a x, no los que se suman.',
        repairs: { 'intercept-as-slope': 'El número que se suma solo desplaza la recta arriba o abajo; la inclinación la da el número que multiplica a x.' },
      }, { prompt: 'Tres rectas: y = 4x − 2, y = x + 7, y = 2x + 3. ¿Cuál sube más rápido de izquierda a derecha?', hint: 'Compara los números que multiplican a x, no los que se suman.', repairs: { 'intercept-as-slope': 'El número que se suma solo desplaza la recta arriba o abajo; la inclinación la da el número que multiplica a x.' } }, { prompt: 'Tres rectas: y = x + 6, y = 0.5x + 9, y = 3x − 4. ¿Cuál sube más rápido de izquierda a derecha?', hint: 'Compara los números que multiplican a x, no los que se suman.', repairs: { 'intercept-as-slope': 'El número que se suma solo desplaza la recta arriba o abajo; la inclinación la da el número que multiplica a x.' } }),
      horizontal: task('Una recta plana', {
        prompt: '¿Verdadero o falso? La recta y = 4 tiene pendiente 0.',
        hint: '¿Cuánto cambia y cuando x aumenta en uno?',
        repairs: { 'horizontal-undefined': 'Una recta horizontal nunca sube: cero dividido entre cualquier cambio en x es 0. La recta de pendiente indefinida es la vertical.' },
      }, { prompt: '¿Verdadero o falso? La recta y = −2 tiene pendiente −2.', hint: '¿Cuánto cambia y cuando x aumenta en uno?', repairs: { 'constant-as-slope': 'Una recta horizontal nunca sube: y no cambia cuando cambia x.' } }, { prompt: '¿Verdadero o falso? La recta y = 7 no tiene pendiente porque está indefinida.', hint: '¿Cuánto cambia y cuando x aumenta en uno?', repairs: { 'horizontal-undefined': 'Una recta horizontal nunca sube: y no cambia cuando cambia x.' } }),
      'write-line': task('Escribe una recta', {
        prompt: 'Escribe la recta que pasa por (0, 1) con pendiente 3, como una expresión en x.',
        hint: 'Empieza por la pendiente por x y suma la ordenada en el origen.',
        repairs: { 'slope-intercept-swap': 'La pendiente multiplica a x; el punto (0, 1) da el número que se suma aparte.' },
      }, { prompt: 'Escribe la recta que pasa por (0, −2) con pendiente 4, como una expresión en x.', hint: 'Empieza por la pendiente por x y suma la ordenada en el origen.', repairs: { 'slope-intercept-swap': 'La pendiente multiplica a x; el punto (0, −2) da el número que se suma aparte.' } }, { prompt: 'Escribe la recta que pasa por (0, 5) con pendiente −3, como una expresión en x.', hint: 'Empieza por la pendiente por x y suma la ordenada en el origen.', repairs: { 'slope-intercept-swap': 'La pendiente multiplica a x; el punto (0, 5) da el número que se suma aparte.' } }),
    },
  },
  'atlas.ohm': {
    rev: 1,
    title: 'Ley de Ohm',
    tasks: {
      'set-current': task('Fija una corriente', {
        table: { caption: 'Corriente en la resistencia de 4 Ω', columns: ['voltaje (V)', 'corriente (A)'] },
        prompt: 'La resistencia es de 4 Ω. Ajusta el voltaje para que circule una corriente de 3 A.',
        hint: 'Cada amperio a través de 4 Ω necesita 4 voltios.',
        repairs: { 'current-equals-voltage': 'El voltaje y la corriente son magnitudes distintas: el voltaje necesario es la corriente por la resistencia.' },
      }),
      current: task('Calcula una corriente', {
        prompt: 'Se aplica un voltaje de 12 V a una resistencia de 4 Ω. ¿Qué corriente circula?',
        hint: 'La corriente es el voltaje dividido entre la resistencia.',
        unit: 'A',
        repairs: { 'multiply-instead-of-divide': 'I = U / R: divide el voltaje entre la resistencia.' },
      }),
      resistance: task('Calcula una resistencia', {
        prompt: 'Una pila de 9 V hace circular una corriente de 0,5 A por una resistencia. ¿Cuál es su valor?',
        hint: 'Despeja R en U = I · R.',
        unit: 'Ω',
        repairs: { 'multiply-instead-of-divide': 'R = U / I: divide el voltaje entre la corriente.' },
      }),
      'double-voltage': task('Duplica el voltaje', {
        prompt: 'La resistencia no cambia y el voltaje se duplica. ¿Qué pasa con la corriente?',
        hint: 'Con una resistencia fija, la corriente es proporcional al voltaje.',
        options: { doubles: 'Se duplica', halves: 'Se reduce a la mitad', same: 'No cambia' },
        repairs: { 'inverse-proportion': 'Con R fija, I = U / R crece en la misma proporción que U.' },
      }),
      'ohm-expr': task('Escribe la ley', {
        prompt: 'Escribe la corriente I en amperios como una expresión del voltaje U para una resistencia de 4 Ω.',
        hint: 'La corriente es el voltaje dividido entre la resistencia.',
        repairs: { 'multiply-instead-of-divide': 'Divide el voltaje entre la resistencia en vez de multiplicar.' },
      }),
    },
  },
  'atlas.binary-search': {
    rev: 2,
    title: 'Búsqueda binaria',
    tasks: {
      'halve-to-four': task('Dividir hasta cuatro elementos', {
        table: { caption: 'Elementos que quedan al dividir 64 elementos a la mitad', columns: ['divisiones', 'elementos que quedan'] },
        prompt: 'Empieza con 64 elementos ordenados. Fija el número de divisiones a la mitad que deja 4 elementos.',
        hint: 'Cada división a la mitad conserva la mitad de lo que queda.',
        repairs: { 'off-by-one': 'Cuenta los pasos, no los números: de 64 a 32 es el primer paso. Sigue desde ahí.' },
      }),
      'halvings-1024': task('Divisiones para 1024 elementos', {
        prompt: '¿Cuántas veces hay que dividir a la mitad 1024 elementos ordenados para quedarse con uno solo?',
        hint: 'Escribe 1024 como potencia de dos.',
        repairs: { 'linear-thinking': 'Cada paso descarta la mitad de lo que queda: cuenta las divisiones por dos, no los elementos quitados. Escribe 1024 como producto de doses y cuéntalos.' },
      }),
      'sorted-required': task('Qué necesita la búsqueda binaria', {
        prompt: '¿Verdadero o falso? La búsqueda binaria encuentra un elemento en una lista desordenada.',
        hint: '¿Cómo sabes qué mitad descartar?',
        repairs: { 'sorted-precondition': 'Descartar media lista solo funciona cuando el orden indica en qué mitad no puede estar el elemento buscado.' },
      }),
      'next-half': task('¿Qué mitad toca?', {
        prompt: 'Buscas el 37 en la lista ordenada 3, 8, 15, 22, 37, 41, 56. El elemento central es 22. ¿Dónde sigues buscando?',
        hint: '¿El elemento que buscas es mayor o menor que el central?',
        options: { left: 'En la mitad izquierda', right: 'En la mitad derecha', restart: 'Otra vez desde el primer elemento' },
        repairs: { 'direction-of-search': 'La lista está en orden ascendente: un valor mayor que el central queda a su derecha.' },
      }),
      'one-step': task('Un paso, en orden', {
        prompt: 'Ordena las partes de un paso de la búsqueda binaria.',
        hint: 'Solo puedes descartar una mitad cuando sabes cómo es el elemento central comparado con el buscado.',
        options: { middle: 'Tomar el elemento central', compare: 'Compararlo con el buscado', discard: 'Descartar la mitad que no puede contener el buscado', repeat: 'Repetir con la mitad restante' },
        repairs: { 'discard-before-compare': 'Solo se sabe qué mitad descartar después de comparar el elemento central con el buscado.' },
      }),
      'items-left-expr': task('Elementos tras n divisiones', {
        prompt: 'Escribe cuántos elementos quedan tras dividir 64 elementos a la mitad n veces, como una expresión en n.',
        hint: 'Cada división a la mitad divide entre 2 una vez más.',
        repairs: { 'linear-thinking': 'Dividir a la mitad divide entre 2 lo que queda cada vez; no resta siempre la misma cantidad.' },
      }),
    },
  },
  'atlas.harmonic': {
    rev: 1,
    title: 'Movimiento armónico',
    tasks: {
      'centre-moving-down': task('Por el centro, hacia abajo', {
        table: { caption: 'Elongación como fracción de la amplitud durante un ciclo', columns: ['fase (grados)', 'elongación / amplitud'] },
        prompt: 'La elongación de la masa es su amplitud por el seno de la fase. Fija la fase en la que la masa pasa por el centro moviéndose hacia abajo.',
        hint: 'En el centro la elongación es cero. ¿Está a punto de crecer o de disminuir?',
        repairs: { 'direction-at-centre': 'La masa pasa por el centro dos veces por ciclo. Fíjate en si la elongación está a punto de volverse positiva o negativa.' },
      }),
      period: task('El periodo a partir de un recuento', {
        prompt: 'Una masa unida a un resorte completa 5 oscilaciones en 10 segundos. ¿Cuál es su periodo?',
        hint: 'El periodo es el tiempo que dura una oscilación completa.',
        unit: 's',
        repairs: { 'period-frequency-swap': 'Divide el tiempo total entre el número de oscilaciones, no al revés.' },
      }),
      frequency: task('La frecuencia a partir del periodo', {
        prompt: 'Una oscilación tiene un periodo de 0,25 segundos. ¿Cuál es su frecuencia?',
        hint: 'La frecuencia cuenta las oscilaciones por segundo.',
        unit: 'Hz',
        repairs: { 'period-frequency-swap': 'La frecuencia es uno dividido entre el periodo: cuántos periodos caben en un segundo.' },
      }),
      'fastest-point': task('Dónde va más rápido', {
        table: { caption: 'Elongación durante un ciclo (fase en radianes)', columns: ['fase (radianes)', 'elongación / amplitud'] },
        prompt: '¿Dónde se mueve la masa más rápido?',
        hint: 'Busca dónde la curva de la elongación es más empinada.',
        options: { centre: 'En el centro', ends: 'En los puntos extremos', between: 'A medio camino entre el centro y un extremo' },
        repairs: { 'speed-at-extremes': 'En un punto extremo la masa se detiene un instante; va acelerando hasta llegar al centro.' },
      }),
      'amplitude-period': task('Más amplitud, mismo ritmo', {
        prompt: '¿Verdadero o falso? Duplicar la amplitud de una masa ideal unida a un resorte duplica su periodo.',
        hint: '¿De qué depende el periodo de un resorte ideal?',
        repairs: { 'amplitude-changes-period': 'En un resorte ideal el periodo solo depende de la masa y de la constante elástica, no de la amplitud de la oscilación.' },
      }),
      'write-motion': task('Escribe el movimiento', {
        prompt: 'Una masa parte del centro moviéndose hacia arriba, con amplitud de 3 cm y periodo de 2 s. Escribe su elongación en centímetros como una expresión en t (segundos).',
        hint: 'Usa la amplitud por sin(ω t), con ω igual a 2π dividido entre el periodo.',
        repairs: { 'omega-from-period': 'Dentro del seno usa 2π dividido entre el periodo: 2π / 2 s da π por segundo, no 2.' },
      }),
    },
  },
  'atlas.parabola': {
    rev: 2,
    title: 'Trasladar una parábola',
    tasks: {
      'shift-right-down': task('Mueve el vértice', {
        table: { caption: 'Puntos de y = x²', columns: ['x', 'y'] },
        prompt: 'Parte de y = x². Mueve el vértice dos unidades a la derecha y una hacia abajo. No cambies la abertura.',
        hint: 'En y = a(x − h)² + k el vértice está en (h, k).',
        repairs: { 'sign-of-h': 'Dentro del paréntesis el signo se invierte: (x − 2)² vale cero en x = 2, así que la curva va hacia la derecha.' },
      }, { prompt: 'Parte de y = x². Mueve el vértice dos unidades a la izquierda y una unidad hacia arriba. No cambies la abertura.', hint: 'En y = a(x − h)² + k el vértice está en (h, k).', repairs: { 'sign-of-h': 'Dentro del paréntesis el signo se invierte: busca la x que hace cero el paréntesis.' } }, { prompt: 'Parte de y = x². Mueve el vértice tres unidades a la derecha y dos unidades hacia abajo. No cambies la abertura.', hint: 'En y = a(x − h)² + k el vértice está en (h, k).', repairs: { 'sign-of-h': 'Dentro del paréntesis el signo se invierte: busca la x que hace cero el paréntesis.' } }),
      'vertex-x': task('Lee el vértice', {
        prompt: 'En y = (x − 3)² + 1, ¿cuál es la coordenada x del vértice?',
        hint: 'El cuadrado es mínimo, cero, donde el paréntesis vale cero.',
        repairs: { 'sign-of-h': 'El paréntesis (x − 3) vale cero en x = 3, no en x = −3.' },
      }, { prompt: 'En y = (x + 4)² − 2, ¿cuál es la coordenada x del vértice?', hint: 'El cuadrado es mínimo, cero, donde el paréntesis vale cero.', repairs: { 'sign-of-h': 'Dentro del paréntesis el signo se invierte: busca la x que hace cero el paréntesis.' } }, { prompt: 'En y = (x − 5)² + 4, ¿cuál es la coordenada x del vértice?', hint: 'El cuadrado es mínimo, cero, donde el paréntesis vale cero.', repairs: { 'sign-of-h': 'Dentro del paréntesis el signo se invierte: busca la x que hace cero el paréntesis.' } }),
      'value-at-4': task('Evalúa la curva trasladada', {
        prompt: 'En y = (x − 2)² − 1, ¿cuánto vale y cuando x = 4?',
        hint: 'Calcula de dentro hacia fuera: primero el paréntesis, luego el cuadrado y después el desplazamiento.',
        repairs: { 'sign-of-h': 'Dentro del paréntesis se resta: 4 − 2, no 4 + 2.', 'forgot-square': 'Eleva el paréntesis al cuadrado antes de restar el desplazamiento.' },
      }, { prompt: 'En y = (x − 1)² − 3, ¿cuánto vale y cuando x = 5?', hint: 'Calcula de dentro hacia fuera: primero el paréntesis, luego el cuadrado y después el desplazamiento.', repairs: { 'sign-of-h': 'Pon el número en lugar de x y deja el signo del paréntesis como está.', 'forgot-square': 'Eleva primero el paréntesis al cuadrado y luego usa el número de fuera.' } }, { prompt: 'En y = (x − 3)² + 2, ¿cuánto vale y cuando x = 7?', hint: 'Calcula de dentro hacia fuera: primero el paréntesis, luego el cuadrado y después el desplazamiento.', repairs: { 'sign-of-h': 'Pon el número en lugar de x y deja el signo del paréntesis como está.', 'forgot-square': 'Eleva primero el paréntesis al cuadrado y luego usa el número de fuera.' } }),
      'turn-over': task('Dale la vuelta', {
        prompt: '¿Qué cambio pone y = x² boca abajo sin mover su vértice?',
        hint: '¿Qué número multiplica a todo el cuadrado?',
        options: { 'neg-a': 'Hacer a negativo', 'neg-h': 'Hacer h negativo', 'neg-k': 'Hacer k negativo' },
        repairs: { 'k-flips': 'k mueve la curva arriba o abajo. Solo el signo de a decide si se abre hacia arriba o hacia abajo.' },
      }, { prompt: '¿Cuál de estas parábolas se abre hacia abajo?\ny = (x − 2)² + 1\ny = −(x + 3)² + 4\ny = x² − 5', hint: '¿Qué número multiplica a todo el cuadrado?', repairs: { 'k-flips': 'El número que va después del cuadrado mueve la curva arriba o abajo. Mira el signo delante del cuadrado.', 'minus-inside': 'Un menos dentro del paréntesis mueve la curva hacia un lado. No le da la vuelta.' } }, { prompt: '¿Cuál de estas parábolas se abre hacia abajo?\ny = −x² + 6\ny = x² − 4\ny = (x − 1)² + 2', hint: '¿Qué número multiplica a todo el cuadrado?', repairs: { 'k-flips': 'El número que va después del cuadrado mueve la curva arriba o abajo. Mira el signo delante del cuadrado.', 'minus-inside': 'Un menos dentro del paréntesis mueve la curva hacia un lado. No le da la vuelta.' } }),
      'write-shifted': task('Escribe la curva trasladada', {
        table: { caption: 'La curva inicial y = x²', columns: ['x', 'y'] },
        prompt: 'Escribe y para la curva y = x² desplazada dos unidades a la derecha y una hacia abajo, como una expresión en x.',
        hint: 'Sustituye x por (x − h) y suma k.',
        repairs: { 'sign-of-h': 'Moverse 2 a la derecha significa (x − 2): la curva alcanza la altura del antiguo vértice cuando x − 2 = 0.' },
      }, { prompt: 'Escribe y para la curva y = x² desplazada tres unidades a la izquierda y dos unidades hacia arriba, como una expresión en x.', hint: 'Sustituye x por (x − h) y suma k.', repairs: { 'sign-of-h': 'Dentro del paréntesis el signo se invierte: busca la x que hace cero el paréntesis.' } }, { prompt: 'Escribe y para la curva y = x² desplazada una unidad a la derecha y tres unidades hacia arriba, como una expresión en x.', hint: 'Sustituye x por (x − h) y suma k.', repairs: { 'sign-of-h': 'Dentro del paréntesis el signo se invierte: busca la x que hace cero el paréntesis.' } }),
    },
  },
  'atlas.powers-of-two': {
    rev: 2,
    title: 'Potencias de dos',
    tasks: {
      'bits-for-32': task('Bits para 32 combinaciones', {
        table: { caption: 'Combinaciones de n bits', columns: ['bits', 'combinaciones'] },
        prompt: 'Fija el número de bits que da exactamente 32 combinaciones distintas.',
        hint: 'Cada bit adicional duplica el número de combinaciones.',
        repairs: { 'off-by-one': 'Cuenta las duplicaciones desde 1: la primera da 2, la segunda 4. Sigue desde ahí.' },
      }),
      'byte-values': task('Los valores de un byte', {
        prompt: '¿Cuántos valores distintos pueden guardar 8 bits?',
        hint: 'Multiplica 2 por sí mismo una vez por cada bit.',
        repairs: {
          'multiply-instead-of-power': '8 bits no dan 2 × 8: cada bit duplica la cantidad, así que 2 se multiplica por sí mismo 8 veces.',
          'largest-value-for-count': '255 es el valor más grande; al contar también el 0 hay un valor más.',
        },
      }),
      'add-a-bit': task('Un bit más', {
        prompt: 'Añadir un bit a un código…',
        hint: 'Cada combinación anterior puede terminar ahora en 0 o en 1.',
        options: { doubles: 'duplica el número de combinaciones', 'plus-one': 'añade una combinación', 'plus-two': 'añade dos combinaciones' },
        repairs: { 'linear-growth': 'Cada combinación anterior aparece dos veces, una terminada en 0 y otra en 1, así que la cantidad se duplica.' },
      }),
      'two-to-ten': task('Dos elevado a diez', {
        prompt: '¿Cuánto es 2^10?',
        hint: 'Parte de 2^8 = 256 y duplica dos veces.',
        repairs: {
          'multiply-instead-of-power': '2^10 significa diez factores 2 multiplicados entre sí, no 2 × 10.',
          'decimal-kilo': '2^10 está cerca de mil, pero no es mil: multiplica los doses.',
        },
      }),
      'order-powers': task('Ordena las potencias', {
        prompt: 'Ordena estos números de menor a mayor.',
        hint: 'Escribe cada uno como un producto y compáralos.',
        repairs: { 'base-exponent-swap': '2³ significa 2 × 2 × 2 = 8, mientras que 3² significa 3 × 3 = 9: se multiplica la base y el exponente cuenta los factores.' },
      }),
      'zero-exponent': task('Cero bits', {
        prompt: '¿Verdadero o falso? 2⁰ = 0.',
        hint: 'Quitar un bit reduce a la mitad el número de combinaciones. Divide 2¹ a la mitad.',
        repairs: { 'zero-exponent': 'Bajar un paso desde 2¹ = 2 lo reduce a la mitad, así que 2⁰ = 1: cero bits todavía permiten una combinación, el código vacío.' },
      }),
      'count-expr': task('Combinaciones de n bits', {
        prompt: 'Escribe el número de combinaciones de n bits como una expresión en n.',
        hint: 'Cada bit multiplica la cantidad por 2.',
        repairs: { 'multiply-instead-of-power': 'Los bits multiplican la cantidad por 2 una y otra vez; 2 × n solo suma 2 por cada bit.' },
      }),
    },
  },
  'atlas.solids': {
    rev: 2,
    title: 'Laboratorio de sólidos: cilindro y cono',
    tasks: {
      'cylinder-volume': task('Volumen de un cilindro', { table: { caption: 'Área del corte a distintas alturas', columns: ['altura del corte (%)', 'área / π (cm²)'] }, prompt: 'El cilindro tiene radio 3 cm y altura 6 cm. Su volumen es un múltiplo de π cm³. ¿Qué múltiplo?', hint: 'Cada corte horizontal de un cilindro es el círculo de la base, de área πr². Apila esa área a lo largo de toda la altura.', repairs: { 'radius-not-squared': 'El área de la base es π por el radio al cuadrado: 3 × 3 = 9, no 3.' } }),
      'predict-cone': task('Predice el cono', { prompt: 'Cambia el cilindro por un cono con la misma base y la misma altura. ¿Qué pasa con el volumen?', hint: 'Mira las áreas de los cortes de un cono: se reducen hacia la punta, y más rápido que en línea recta.', options: { same: 'Sigue igual', half: 'Se reduce a la mitad', third: 'Baja a un tercio' }, repairs: { 'cone-half-cylinder': 'El radio del corte baja en línea recta, pero su área baja con el cuadrado, así que el cono conserva menos de la mitad: un tercio.' } }),
      'cone-volume': task('Volumen de un cono', { table: { caption: 'Área del corte a distintas alturas', columns: ['altura del corte (%)', 'área / π (cm²)'] }, prompt: 'El cono tiene radio 3 cm y altura 6 cm. Su volumen es un múltiplo de π cm³. ¿Qué múltiplo?', hint: 'Un cono contiene un tercio del cilindro con la misma base y altura.', repairs: { 'cone-half-cylinder': 'La mitad del cilindro sería 27. Las áreas de los cortes bajan con el cuadrado de la altura que queda, así que el cono contiene un tercio del cilindro.', 'cone-as-cylinder': '54 es el cilindro con la misma base y altura. El cono se estrecha hasta un punto, así que contiene menos.' } }),
      'cone-slice': task('Corte a media altura', { table: { caption: 'Área del corte a distintas alturas', columns: ['altura del corte (%)', 'área / π (cm²)'] }, prompt: 'Un cono tiene radio 4 cm y altura 8 cm. Córtalo en horizontal a media altura. El corte es un círculo cuya área es un múltiplo de π cm². ¿Qué múltiplo?', hint: 'A media altura, el radio del corte es la mitad del radio de la base. El área crece con el cuadrado del radio.', repairs: { 'area-scales-linearly': 'La mitad del radio da un cuarto del área, no la mitad.' } }),
      'cone-formula': task('Escribe el volumen del cono', { prompt: 'Escribe el volumen de un cono dividido entre π, como una expresión en su radio r y su altura h.', hint: 'Empieza por el cilindro, r²h, y toma la fracción que conserva un cono.', repairs: { 'cone-half-cylinder': 'Un cono conserva un tercio del cilindro r²h, no la mitad.', 'radius-not-squared': 'El área de la base crece con el cuadrado del radio: r², no r.' } }),
    },
  },
}

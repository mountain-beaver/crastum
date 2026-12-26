// Spanish texts of packs/lessons/derivative.json: by task id, version, option key and misconception tag.
import type { PackText } from '../types'

const text: PackText = {
  rev: 1,
  title: 'La derivada como pendiente',
  tasks: {
    average: {
      title: 'Velocidad entre dos momentos',
      versions: [
        {
          prompt: 'Una bola rueda por una rampa: al cabo de t segundos ha recorrido t² metros. ¿Cuál es su velocidad media entre el segundo 1 y el segundo 4?',
          hint: 'La velocidad media es la distancia recorrida en un intervalo dividida entre el tiempo que dura ese intervalo.',
          unit: 'm/s',
          repairs: {
            'not-divided': 'Estos son los metros recorridos en ese intervalo. Una velocidad son metros por segundo, así que divídelos entre los segundos que han pasado.',
            'from-start': 'Esta es la velocidad media desde el principio del todo. La pregunta se refiere solo al tiempo a partir del segundo 1.',
            'wrong-time': 'Los metros están bien, pero se recorrieron en 3 s, no en 4 s.',
          },
        },
        {
          prompt: 'Una bola rueda por una rampa: al cabo de t segundos ha recorrido t² metros. ¿Cuál es su velocidad media entre el segundo 2 y el segundo 5?',
          hint: 'La velocidad media es la distancia recorrida en un intervalo dividida entre el tiempo que dura ese intervalo.',
          unit: 'm/s',
          repairs: {
            'not-divided': 'Estos son los metros recorridos en ese intervalo. Una velocidad son metros por segundo, así que divídelos entre los segundos que han pasado.',
            'from-start': 'Esta es la velocidad media desde el principio del todo. La pregunta se refiere solo al tiempo a partir del segundo 2.',
            'wrong-time': 'Los metros están bien, pero se recorrieron en 3 s, no en 5 s.',
          },
        },
        {
          prompt: 'Una bola rueda por una rampa: al cabo de t segundos ha recorrido t² metros. ¿Cuál es su velocidad media entre el segundo 3 y el segundo 5?',
          hint: 'La velocidad media es la distancia recorrida en un intervalo dividida entre el tiempo que dura ese intervalo.',
          unit: 'm/s',
          repairs: {
            'not-divided': 'Estos son los metros recorridos en ese intervalo. Una velocidad son metros por segundo, así que divídelos entre los segundos que han pasado.',
            'from-start': 'Esta es la velocidad media desde el principio del todo. La pregunta se refiere solo al tiempo a partir del segundo 3.',
            'wrong-time': 'Los metros están bien, pero se recorrieron en 2 s, no en 5 s.',
          },
        },
        {
          prompt: 'Una bola rueda por una rampa: al cabo de t segundos ha recorrido t² metros. ¿Cuál es su velocidad media entre el segundo 1 y el segundo 3?',
          hint: 'La velocidad media es la distancia recorrida en un intervalo dividida entre el tiempo que dura ese intervalo.',
          unit: 'm/s',
          repairs: {
            'not-divided': 'Estos son los metros recorridos en ese intervalo. Una velocidad son metros por segundo, así que divídelos entre los segundos que han pasado.',
            'from-start': 'Esta es la velocidad media desde el principio del todo. La pregunta se refiere solo al tiempo a partir del segundo 1.',
          },
        },
      ],
    },
    simplify: {
      title: 'Simplifica la h',
      versions: [
        {
          prompt: 'Sea f(x) = x². Simplifica (f(3 + h) − f(3)) / h, donde h no es 0. Escribe el resultado usando h.',
          hint: 'Desarrolla el cuadrado, resta y solo entonces divide cada término entre h.',
          repairs: {
            'h-dropped': 'A este número tiende la pendiente. Mientras h no sea 0, sigue habiendo una parte con h: consérvala.',
            'not-divided': 'Esto es el numerador. Todavía hay que dividir entre h sus dos términos.',
            'square-of-sum': 'Falta el término central: (3 + h)² es 9 + 6h + h², no 9 + h².',
          },
        },
        {
          prompt: 'Sea f(x) = x². Simplifica (f(5 + h) − f(5)) / h, donde h no es 0. Escribe el resultado usando h.',
          hint: 'Desarrolla el cuadrado, resta y solo entonces divide cada término entre h.',
          repairs: {
            'h-dropped': 'A este número tiende la pendiente. Mientras h no sea 0, sigue habiendo una parte con h: consérvala.',
            'not-divided': 'Esto es el numerador. Todavía hay que dividir entre h sus dos términos.',
            'square-of-sum': 'Falta el término central: (5 + h)² es 25 + 10h + h², no 25 + h².',
          },
        },
        {
          prompt: 'Sea f(x) = 2x². Simplifica (f(1 + h) − f(1)) / h, donde h no es 0. Escribe el resultado usando h.',
          hint: 'Desarrolla el cuadrado, resta y solo entonces divide cada término entre h.',
          repairs: {
            'h-dropped': 'A este número tiende la pendiente. Mientras h no sea 0, sigue habiendo una parte con h: consérvala.',
            'not-divided': 'Esto es el numerador. Todavía hay que dividir entre h sus dos términos.',
            'square-of-sum': 'Falta el término central: 2(1 + h)² es 2 + 4h + 2h², no 2 + 2h².',
          },
        },
        {
          prompt: 'Sea f(x) = x² + 7. Simplifica (f(4 + h) − f(4)) / h, donde h no es 0. Escribe el resultado usando h.',
          hint: 'Desarrolla el cuadrado, resta y solo entonces divide cada término entre h.',
          repairs: {
            'h-dropped': 'A este número tiende la pendiente. Mientras h no sea 0, sigue habiendo una parte con h: consérvala.',
            'not-divided': 'Esto es el numerador. Todavía hay que dividir entre h sus dos términos.',
            'square-of-sum': 'Falta el término central: (4 + h)² es 16 + 8h + h², no 16 + h².',
          },
        },
      ],
    },
    'zero-over-zero': {
      title: 'Encuentra el error',
      versions: [
        {
          prompt: 'Una bola ha recorrido t² metros al cabo de t segundos. Sam quiere saber su velocidad en el segundo 3. Pone directamente h = 0 en (f(3 + h) − f(3)) / h, obtiene 0/0 y escribe: la velocidad es 0. ¿Dónde está el error?',
          hint: '0/0 no es un número. ¿Qué hay que hacer con h antes de acercarla a cero?',
          options: {
            cancel: '0/0 no dice nada: primero se cancela h y después se la hace pequeña',
            average: 'Había que dividir 9 metros entre 3 segundos',
            none: 'En un solo instante no hay velocidad, así que no hay nada que buscar',
            one: 'Había que tomar h = 1, el paso más pequeño',
          },
          repairs: {
            average: '9/3 = 3 m/s es la media desde el principio. La bola iba más despacio al empezar, así que en el segundo 3 va más rápido que eso.',
            none: 'Un velocímetro sí marca un número en cada instante. Es el valor al que tienden las velocidades medias cuando el tiempo entre medidas se reduce.',
            one: 'h no tiene que ser un número entero de segundos. Puede valer 0,1 o 0,001, y cuanto menor es, más te acercas.',
          },
        },
        {
          prompt: 'Una bola ha recorrido t² metros al cabo de t segundos. Para el segundo 5, Kim ha simplificado la pendiente y ha obtenido 10 + h. Luego ha puesto h = 1, como el paso más pequeño, y ha escrito: la velocidad es 11 m/s. ¿Dónde está el error?',
          hint: 'Prueba h = 0,1 y h = 0,01 en 10 + h. ¿Hacia dónde van los valores?',
          options: {
            divide: 'Todavía había que dividir 10 + h entre h',
            zero: 'Había que poner h = 0 desde el principio',
            limit: 'No hay una h mínima: 10 + h se acerca a 10 tanto como quieras',
            fine: 'No hay error: 11 m/s es correcto',
          },
          repairs: {
            divide: 'La división ya está hecha: 10h + h² dividido entre h es exactamente 10 + h.',
            zero: 'Al principio del todo, h = 0 da 0/0, que no dice nada. Por eso primero se cancela h.',
            fine: '11 m/s es la media de todo el segundo siguiente, y la bola no deja de acelerar. En el propio segundo 5 va más despacio.',
          },
        },
        {
          prompt: 'Una bola ha recorrido t² metros al cabo de t segundos. Para hallar su velocidad en el segundo 5, Leo divide 25 metros entre 5 segundos y obtiene 5 m/s. ¿Dónde está el error?',
          hint: '¿Se movió la bola a la misma velocidad durante los cinco segundos?',
          options: {
            subtract: 'Había que restar: 25 − 5 = 20',
            average: '5 m/s es la media desde el principio, y la bola no deja de acelerar',
            none: 'En un solo instante la velocidad es 0',
            fine: 'No hay error: la velocidad es distancia entre tiempo',
          },
          repairs: {
            subtract: 'Restar segundos a metros no tiene sentido. La velocidad es una distancia dividida entre un tiempo, solo que aquí un tiempo muy corto alrededor del segundo 5.',
            none: 'En un instante la bola recorre 0 metros, pero en 0 segundos. Eso es 0/0, no una velocidad de 0.',
            fine: 'Eso vale mientras la velocidad no cambie. Esta bola parte del reposo y cada segundo recorre más metros.',
          },
        },
      ],
    },
    'slope-graph': {
      title: 'De la gráfica a su pendiente',
      versions: [
        {
          prompt: 'Una bañera se llena: el nivel del agua sube deprisa, luego cada vez más despacio y al final se queda igual. ¿Qué hace la derivada del nivel?',
          hint: 'No mires lo alta que está el agua. Pregúntate solo a qué ritmo cambia el nivel en cada momento.',
          options: {
            fall: 'Empieza alta, baja hasta cero y se queda en cero',
            copy: 'Sube y luego se queda en su valor más alto',
            negative: 'Empieza alta, baja y pasa por debajo de cero',
            const: 'Se mantiene en un mismo valor por encima de cero',
          },
          repairs: {
            copy: 'Eso es el propio nivel. La derivada muestra lo rápido que cambia, y al final no cambia en absoluto.',
            negative: 'Estar por debajo de cero significaría que el agua baja. Solo sube más despacio, así que la derivada es pequeña, pero no negativa.',
            const: 'Un solo valor significaría que el nivel sube siempre al mismo ritmo. Aquí va frenando.',
          },
        },
        {
          prompt: 'Alguien lanza una pelota en vertical hacia arriba y la atrapa a la misma altura. ¿Qué hace la derivada de su altura durante el vuelo?',
          hint: 'Pregúntate dónde crece la altura, dónde se detiene un momento y dónde disminuye.',
          options: {
            cross: 'Empieza por encima de cero, pasa por cero arriba y acaba por debajo',
            copy: 'Empieza en cero, es máxima arriba y termina en cero',
            positive: 'Sigue por encima de cero, porque la altura nunca es negativa',
            vee: 'Es grande en los dos extremos y nunca baja de cero',
          },
          repairs: {
            copy: 'Eso es la propia altura. En lo más alto la pelota se detiene un instante, así que ahí la derivada vale 0.',
            positive: 'El signo de la derivada no habla de la altura, sino de la dirección: en la bajada la altura disminuye.',
            vee: 'Eso es la rapidez de la pelota sin contar la dirección. En la bajada la altura disminuye, así que la derivada es negativa.',
          },
        },
        {
          prompt: 'Un globo desciende: primero deprisa, luego cada vez más despacio, y al final queda en el suelo. ¿Qué hace la derivada de su altura?',
          hint: 'Mientras la altura disminuye, ¿qué signo tiene la derivada? ¿Y cuánto vale cuando nada cambia?',
          options: {
            climb: 'Empieza por debajo de cero, sube hasta cero y ahí se queda',
            copy: 'Empieza alta, baja y se queda en cero',
            more: 'Empieza en cero y baja cada vez más',
            const: 'Se mantiene en un mismo valor por debajo de cero',
          },
          repairs: {
            copy: 'Eso es la propia altura. Mientras el globo desciende, su altura disminuye, así que la derivada está por debajo de cero.',
            more: 'Eso sería un globo que cae cada vez más rápido. Este va frenando, así que la derivada vuelve a cero.',
            const: 'Un solo valor significaría que baja todo el tiempo al mismo ritmo. Aquí va frenando.',
          },
        },
      ],
    },
    nearby: {
      title: 'Un poco más adelante',
      versions: [
        {
          prompt: 'A las 14:00 un teléfono tiene un 80 % de carga, y la derivada de la carga es de −12 % por hora. ¿Cuánta queda a las 14:10, si el ritmo apenas cambia?',
          hint: 'La derivada dice cuánto cambia algo en una unidad de tiempo. Averigua qué parte de esa unidad ha pasado.',
          unit: '%',
          repairs: {
            'whole-unit': 'Esta es la carga al cabo de una hora entera. Solo han pasado 10 minutos, una sexta parte.',
            'wrong-sign': 'La derivada es negativa: la carga baja, no sube.',
            'units-mixed': 'El 12 es el cambio en una hora, no en un minuto. 10 minutos son una sexta parte de una hora.',
          },
        },
        {
          prompt: 'Una taza de té está a 70 °C, y la derivada de su temperatura es de −3 °C por minuto. ¿A qué temperatura estará al cabo de 20 segundos, si el ritmo apenas cambia?',
          hint: 'La derivada dice cuánto cambia algo en una unidad de tiempo. Averigua qué parte de esa unidad ha pasado.',
          unit: '°C',
          repairs: {
            'whole-unit': 'Esta es la temperatura al cabo de un minuto entero. Solo han pasado 20 segundos, un tercio.',
            'wrong-sign': 'La derivada es negativa: el té se enfría.',
            'units-mixed': 'El 3 es el cambio en un minuto, no en un segundo. 20 segundos son un tercio de minuto.',
          },
        },
        {
          prompt: 'Un depósito tiene 200 litros, y la derivada de su volumen es de 30 litros por hora. ¿Cuántos litros tendrá al cabo de 10 minutos, si el ritmo apenas cambia?',
          hint: 'La derivada dice cuánto cambia algo en una unidad de tiempo. Averigua qué parte de esa unidad ha pasado.',
          unit: 'L',
          repairs: {
            'whole-unit': 'Este es el volumen al cabo de una hora entera. Solo han pasado 10 minutos, una sexta parte.',
            'wrong-sign': 'La derivada es positiva: el depósito se está llenando.',
            'units-mixed': 'El 30 es el cambio en una hora, no en un minuto. 10 minutos son una sexta parte de una hora.',
          },
        },
        {
          prompt: 'Un avión está a 9000 metros, y la derivada de su altura es de −600 metros por minuto. ¿A qué altura estará al cabo de 15 segundos, si el ritmo apenas cambia?',
          hint: 'La derivada dice cuánto cambia algo en una unidad de tiempo. Averigua qué parte de esa unidad ha pasado.',
          unit: 'm',
          repairs: {
            'whole-unit': 'Esta es la altura al cabo de un minuto entero. Solo han pasado 15 segundos, una cuarta parte.',
            'wrong-sign': 'La derivada es negativa: el avión está descendiendo.',
            'units-mixed': 'El 600 es el cambio en un minuto, no en un segundo. 15 segundos son un cuarto de minuto.',
          },
        },
      ],
    },
    corner: {
      title: 'Un pico',
      versions: [
        {
          prompt: 'Un taxi cuesta 5 euros los primeros 3 km y luego 2 euros por cada kilómetro más. ¿Cuál es la derivada del precio justo en los 3 km?',
          hint: 'Halla la pendiente un poco a la izquierda de este punto y un poco a su derecha. ¿Coinciden?',
          options: {
            none: 'No existe: 0 a la izquierda, 2 a la derecha',
            mean: 'Vale 1, justo entre 0 y 2',
            right: 'Vale 2, porque el taxímetro ya corre',
            left: 'Vale 0, porque el precio sigue en 5 euros',
          },
          repairs: {
            mean: 'Ninguna recta de pendiente 1 acompaña a esta gráfica por ningún lado. La media de dos pendientes no es la pendiente de la curva.',
            right: 'El 2 es correcto justo después de los 3 km. Llega desde el otro lado y obtienes 0, así que no hay un único número.',
            left: 'El 0 es correcto justo antes de los 3 km. Llega desde el otro lado y obtienes 2, así que no hay un único número.',
          },
        },
        {
          prompt: 'Sea f(x) = |x − 4|. ¿Cuál es su derivada en x = 4?',
          hint: 'Halla la pendiente un poco a la izquierda de este punto y un poco a su derecha. ¿Coinciden?',
          options: {
            none: 'No existe: −1 a la izquierda, 1 a la derecha',
            mean: 'Vale 0, justo entre −1 y 1',
            right: 'Vale 1, porque desde ahí la gráfica sube',
            left: 'Vale 0, porque es el punto más bajo',
          },
          repairs: {
            mean: 'Aquí ninguna recta horizontal se confunde con la gráfica, por mucho que te acerques. La media de dos pendientes no es la pendiente de la curva.',
            right: 'El 1 es correcto a la derecha de 4. Llega desde la izquierda y obtienes −1, así que no hay un único número.',
            left: 'En el fondo de una curva suave la pendiente es 0. Aquí el fondo es un pico, y sigue siendo un pico por mucho que lo amplíes.',
          },
        },
        {
          prompt: 'En una bañera entra agua a 6 litros por minuto. En el minuto 5 se cierra el grifo de golpe. ¿Cuál es la derivada del volumen justo en el minuto 5?',
          hint: 'Halla la pendiente un poco a la izquierda de este punto y un poco a su derecha. ¿Coinciden?',
          options: {
            none: 'No existe: 6 a la izquierda, 0 a la derecha',
            mean: 'Vale 3, justo entre 6 y 0',
            right: 'Vale 0, porque el grifo ya está cerrado',
            left: 'Vale 6, porque el agua aún corría',
          },
          repairs: {
            mean: 'En ningún momento entró el agua a 3 litros por minuto. La media de dos pendientes no es la pendiente de la curva.',
            right: 'El 0 es correcto justo después del minuto 5. Llega desde el otro lado y obtienes 6, así que no hay un único número.',
            left: 'El 6 es correcto justo antes del minuto 5. Llega desde el otro lado y obtienes 0, así que no hay un único número.',
          },
        },
      ],
    },
  },
}

export default text

// Spanish texts of packs/lessons/gradient-descent.json: by task id, version, option key and misconception tag.
import type { PackText } from '../types'

const text: PackText = {
  rev: 1,
  title: 'Descenso de gradiente',
  tasks: {
    'one-step': {
      title: 'Un paso cuesta abajo',
      versions: [
        {
          prompt: 'Un dial está en w = 2. Allí la pendiente de la pérdida es −3 y el tamaño del paso es 0,1. ¿Dónde queda el dial tras un paso de descenso de gradiente?',
          hint: 'La posición nueva es la anterior menos el tamaño del paso por la pendiente. Cuidado con el signo de la pendiente.',
          repairs: {
            uphill: 'Esto es un paso cuesta arriba. La regla resta el tamaño del paso por la pendiente, así que aquí el dial va hacia la derecha.',
            'whole-slope': 'Se ha restado la pendiente entera. Primero multiplícala por el tamaño del paso y solo después resta.',
            'step-only': 'Esto es la longitud del paso. Se pregunta dónde queda el dial, así que parte de su posición anterior.',
          },
        },
        {
          prompt: 'Un dial está en w = 5. Allí la pendiente de la pérdida es 4 y el tamaño del paso es 0,2. ¿Dónde queda el dial tras un paso de descenso de gradiente?',
          hint: 'La posición nueva es la anterior menos el tamaño del paso por la pendiente. Cuidado con el signo de la pendiente.',
          repairs: {
            uphill: 'Esto es un paso cuesta arriba. La regla resta el tamaño del paso por la pendiente, así que aquí el dial va hacia la izquierda.',
            'whole-slope': 'Se ha restado la pendiente entera. Primero multiplícala por el tamaño del paso y solo después resta.',
            'step-only': 'Esto es la longitud del paso. Se pregunta dónde queda el dial, así que parte de su posición anterior.',
          },
        },
        {
          prompt: 'Un dial está en w = −1. Allí la pendiente de la pérdida es −6 y el tamaño del paso es 0,5. ¿Dónde queda el dial tras un paso de descenso de gradiente?',
          hint: 'La posición nueva es la anterior menos el tamaño del paso por la pendiente. Cuidado con el signo de la pendiente.',
          repairs: {
            uphill: 'Esto es un paso cuesta arriba. La regla resta el tamaño del paso por la pendiente, así que aquí el dial va hacia la derecha.',
            'whole-slope': 'Se ha restado la pendiente entera. Primero multiplícala por el tamaño del paso y solo después resta.',
            'step-only': 'Esto es la longitud del paso. Se pregunta dónde queda el dial, así que parte de su posición anterior.',
          },
        },
        {
          prompt: 'Un dial está en w = −2. Allí la pendiente de la pérdida es 5 y el tamaño del paso es 0,1. ¿Dónde queda el dial tras un paso de descenso de gradiente?',
          hint: 'La posición nueva es la anterior menos el tamaño del paso por la pendiente. Cuidado con el signo de la pendiente.',
          repairs: {
            uphill: 'Esto es un paso cuesta arriba. La regla resta el tamaño del paso por la pendiente, así que aquí el dial va hacia la izquierda.',
            'whole-slope': 'Se ha restado la pendiente entera. Primero multiplícala por el tamaño del paso y solo después resta.',
            'step-only': 'Esto es la longitud del paso. Se pregunta dónde queda el dial, así que parte de su posición anterior.',
          },
        },
      ],
    },
    'step-size': {
      title: 'Qué hace el tamaño del paso',
      versions: [
        {
          prompt: 'En esta curva de pérdida la pendiente en cualquier punto es 4w, así que el fondo está en w = 0. El dial empieza en w = 1 y el tamaño del paso es 0,4. ¿Qué hará, paso tras paso?',
          hint: 'Da un paso a mano. Luego compara la posición nueva con la anterior: ¿a qué lado de cero queda? ¿Está más cerca?',
          options: {
            creep: 'Se acerca por un lado y nunca cruza el fondo',
            bounce: 'Salta por encima del fondo cada vez y aun así se acerca',
            escape: 'Salta por encima del fondo cada vez y se aleja más',
            land: 'Cae en el fondo con un solo paso y ahí se queda',
          },
          repairs: {
            creeps: 'Un paso da 1 − 0,4 · 4 = −0,6. El signo ha cambiado, así que el dial ya está al otro lado.',
            escapes: 'Sí cruza el fondo, pero mira la distancia: era 1 y ha pasado a ser 0,6. La siguiente es 0,36.',
            lands: 'Para caer de una vez, el tamaño del paso por la pendiente tiene que ser exactamente 1. Aquí es 0,4 · 4 = 1,6, se pasa de largo.',
          },
        },
        {
          prompt: 'En esta curva de pérdida la pendiente en cualquier punto es 4w, así que el fondo está en w = 0. El dial empieza en w = 1 y el tamaño del paso es 0,1. ¿Qué hará, paso tras paso?',
          hint: 'Da un paso a mano. Luego compara la posición nueva con la anterior: ¿a qué lado de cero queda? ¿Está más cerca?',
          options: {
            creep: 'Se acerca por un lado y nunca cruza el fondo',
            bounce: 'Salta por encima del fondo cada vez y aun así se acerca',
            escape: 'Salta por encima del fondo cada vez y se aleja más',
            land: 'Cae en el fondo con un solo paso y ahí se queda',
          },
          repairs: {
            bounces: 'Un paso da 1 − 0,1 · 4 = 0,6. El signo es el mismo, así que no ha cruzado el fondo.',
            escapes: 'Un paso da 1 − 0,1 · 4 = 0,6. Eso está más cerca de cero y al mismo lado.',
            lands: 'Para caer de una vez, el tamaño del paso por la pendiente tiene que ser exactamente 1. Aquí es solo 0,4.',
          },
        },
        {
          prompt: 'En esta curva de pérdida la pendiente en cualquier punto es 4w, así que el fondo está en w = 0. El dial empieza en w = 1 y el tamaño del paso es 0,6. ¿Qué hará, paso tras paso?',
          hint: 'Da un paso a mano. Luego compara la posición nueva con la anterior: ¿a qué lado de cero queda? ¿Está más cerca?',
          options: {
            creep: 'Se acerca por un lado y nunca cruza el fondo',
            bounce: 'Salta por encima del fondo cada vez y aun así se acerca',
            escape: 'Salta por encima del fondo cada vez y se aleja más',
            land: 'Cae en el fondo con un solo paso y ahí se queda',
          },
          repairs: {
            creeps: 'Un paso da 1 − 0,6 · 4 = −1,4. El signo ha cambiado, así que ha cruzado el fondo.',
            bounces: 'Sí cruza el fondo, pero la distancia era 1 y ha pasado a ser 1,4. La siguiente pendiente es más empinada, así que el siguiente salto es más largo.',
            lands: 'Para caer de una vez, el tamaño del paso por la pendiente tiene que ser exactamente 1. Aquí es 0,6 · 4 = 2,4, muy por encima.',
          },
        },
        {
          prompt: 'En esta curva de pérdida la pendiente en cualquier punto es 4w, así que el fondo está en w = 0. El dial empieza en w = 1 y el tamaño del paso es 0,25. ¿Qué hará, paso tras paso?',
          hint: 'Da un paso a mano. Luego compara la posición nueva con la anterior: ¿a qué lado de cero queda? ¿Está más cerca?',
          options: {
            creep: 'Se acerca por un lado y nunca cruza el fondo',
            bounce: 'Salta por encima del fondo cada vez y aun así se acerca',
            escape: 'Salta por encima del fondo cada vez y se aleja más',
            land: 'Cae en el fondo con un solo paso y ahí se queda',
          },
          repairs: {
            creeps: 'Un paso da 1 − 0,25 · 4 = 0. Ya no queda distancia para acercarse poco a poco.',
            bounces: 'Un paso da 1 − 0,25 · 4 = 0. El dial se detiene en el fondo y no lo cruza.',
            escapes: 'Un paso da 1 − 0,25 · 4 = 0. En el fondo la pendiente es 0, así que el siguiente paso también es 0.',
          },
        },
      ],
    },
    'one-jump': {
      title: 'Al fondo de un solo paso',
      versions: [
        {
          prompt: 'Otra curva de pérdida: su pendiente en cualquier punto es 5w. El dial está en w = 3. ¿Qué tamaño de paso lo lleva al fondo, w = 0, en exactamente un paso?',
          hint: 'El paso tiene que cubrir toda la distancia hasta el fondo. Calcula la pendiente en el punto donde está el dial y mira por cuánto hay que multiplicarla.',
          repairs: {
            'copied-model': 'El 0,5 servía para la curva de antes, donde la pendiente es 2w. Esta curva es más empinada: la pendiente en este punto es 15.',
            'slope-factor': 'Aquí la pendiente no es 5, sino 5 · 3 = 15. El tamaño del paso por 15 tiene que ser igual a 3.',
          },
        },
        {
          prompt: 'Otra curva de pérdida: su pendiente en cualquier punto es 4w. El dial está en w = 6. ¿Qué tamaño de paso lo lleva al fondo, w = 0, en exactamente un paso?',
          hint: 'El paso tiene que cubrir toda la distancia hasta el fondo. Calcula la pendiente en el punto donde está el dial y mira por cuánto hay que multiplicarla.',
          repairs: {
            'copied-model': 'El 0,5 servía para la curva de antes, donde la pendiente es 2w. Esta curva es más empinada: la pendiente en este punto es 24.',
            'slope-factor': 'Aquí la pendiente no es 4, sino 4 · 6 = 24. El tamaño del paso por 24 tiene que ser igual a 6.',
          },
        },
        {
          prompt: 'Otra curva de pérdida: su pendiente en cualquier punto es 10w. El dial está en w = 2. ¿Qué tamaño de paso lo lleva al fondo, w = 0, en exactamente un paso?',
          hint: 'El paso tiene que cubrir toda la distancia hasta el fondo. Calcula la pendiente en el punto donde está el dial y mira por cuánto hay que multiplicarla.',
          repairs: {
            'copied-model': 'El 0,5 servía para la curva de antes, donde la pendiente es 2w. Esta curva es más empinada: la pendiente en este punto es 20.',
            'slope-factor': 'Aquí la pendiente no es 10, sino 10 · 2 = 20. El tamaño del paso por 20 tiene que ser igual a 2.',
          },
        },
        {
          prompt: 'Otra curva de pérdida: su pendiente en cualquier punto es 8w. El dial está en w = 2. ¿Qué tamaño de paso lo lleva al fondo, w = 0, en exactamente un paso?',
          hint: 'El paso tiene que cubrir toda la distancia hasta el fondo. Calcula la pendiente en el punto donde está el dial y mira por cuánto hay que multiplicarla.',
          repairs: {
            'copied-model': 'El 0,5 servía para la curva de antes, donde la pendiente es 2w. Esta curva es más empinada: la pendiente en este punto es 16.',
            'slope-factor': 'Aquí la pendiente no es 8, sino 8 · 2 = 16. El tamaño del paso por 16 tiene que ser igual a 2.',
          },
        },
      ],
    },
    'two-knobs': {
      title: 'Encuentra el error',
      versions: [
        {
          prompt: 'Un paso con dos diales. Ahora a = 4 y b = 1. La pendiente según a es 2, según b es −6 y el tamaño del paso es 0,5. ¿Cuál es la primera línea errónea de esta solución?\n1. El paso de a: 0,5 · 2 = 1\n2. Nueva a: 4 − 1 = 3\n3. El paso de b: 0,5 · (−6) = −3\n4. Nueva b: 1 − 3 = −2',
          hint: 'Comprueba cada línea con la regla: cada dial tiene su propia pendiente y el paso se resta.',
          options: {
            '1': 'Línea 1',
            '2': 'Línea 2',
            '3': 'Línea 3',
            '4': 'Línea 4',
          },
          repairs: {
            'line-1': 'La línea 1 está bien: el tamaño del paso, 0,5, por la pendiente según a, que es 2.',
            'line-2': 'La línea 2 está bien: el paso se resta, 4 − 1 = 3.',
            'line-3': 'La línea 3 está bien: la pendiente según b es negativa, así que el paso también lo es, −3. Mira ahora qué se hace con él.',
          },
        },
        {
          prompt: 'Un paso con dos diales. Ahora a = 3 y b = 2. La pendiente según a es 4, según b es −2 y el tamaño del paso es 0,5. ¿Cuál es la primera línea errónea de esta solución?\n1. El paso de a: 0,5 · 4 = 2\n2. Nueva a: 3 − 2 = 1\n3. El paso de b: 0,5 · 4 = 2\n4. Nueva b: 2 − 2 = 0',
          hint: 'Comprueba cada línea con la regla: cada dial tiene su propia pendiente y el paso se resta.',
          options: {
            '1': 'Línea 1',
            '2': 'Línea 2',
            '3': 'Línea 3',
            '4': 'Línea 4',
          },
          repairs: {
            'line-1': 'La línea 1 está bien: el tamaño del paso, 0,5, por la pendiente según a, que es 4.',
            'line-2': 'La línea 2 está bien: el paso se resta, 3 − 2 = 1.',
            'line-4': 'La línea 4 solo repite un error anterior: el paso que resta ya estaba mal. ¿Qué pendiente se usó para calcularlo?',
          },
        },
        {
          prompt: 'Un paso con dos diales. Ahora a = 6 y b = 5. La pendiente según a es 2, según b es 4 y el tamaño del paso es 0,5. ¿Cuál es la primera línea errónea de esta solución?\n1. El paso de a: 0,5 · 2 = 1\n2. Nueva a: 6 + 1 = 7\n3. El paso de b: 0,5 · 4 = 2\n4. Nueva b: 5 − 2 = 3',
          hint: 'Comprueba cada línea con la regla: cada dial tiene su propia pendiente y el paso se resta.',
          options: {
            '1': 'Línea 1',
            '2': 'Línea 2',
            '3': 'Línea 3',
            '4': 'Línea 4',
          },
          repairs: {
            'line-1': 'La línea 1 está bien: el tamaño del paso, 0,5, por la pendiente según a, que es 2.',
            'line-3': 'La línea 3 está bien: b tiene su propia pendiente, 4, y 0,5 · 4 = 2.',
            'line-4': 'La línea 4 está bien: el paso se resta, 5 − 2 = 3.',
          },
        },
        {
          prompt: 'Un paso con dos diales. Ahora a = 5 y b = 3. La pendiente según a es 6, según b es 2 y el tamaño del paso es 0,5. ¿Cuál es la primera línea errónea de esta solución?\n1. El paso de a: 6 − 0,5 = 5,5\n2. Nueva a: 5 − 5,5 = −0,5\n3. El paso de b: 0,5 · 2 = 1\n4. Nueva b: 3 − 1 = 2',
          hint: 'Comprueba cada línea con la regla: cada dial tiene su propia pendiente y el paso se resta.',
          options: {
            '1': 'Línea 1',
            '2': 'Línea 2',
            '3': 'Línea 3',
            '4': 'Línea 4',
          },
          repairs: {
            'line-2': 'La línea 2 resta el paso, como debe. El paso en sí ya estaba mal antes.',
            'line-3': 'La línea 3 está bien: el tamaño del paso, 0,5, por la pendiente según b, que es 2.',
            'line-4': 'La línea 4 está bien: el paso se resta, 3 − 1 = 2.',
          },
        },
      ],
    },
    stuck: {
      title: 'Por qué se detuvo',
      versions: [
        {
          prompt: 'El mismo modelo se ha entrenado dos veces desde puntos de partida distintos. El entrenamiento A se detuvo con una pérdida de 0,9 y el B con 0,2. En los dos la pendiente es ahora 0. ¿Por qué mil pasos más no ayudarán al entrenamiento A?',
          hint: 'Fíjate en cómo se calcula un paso cuando la pendiente es cero.',
          options: {
            small: 'El paso era demasiado pequeño para llegar hasta allí',
            best: '0,9 es la menor pérdida que puede tener este modelo',
            zero: 'Cada paso es el tamaño del paso por 0',
            worn: 'El tamaño del paso se gasta después de muchos pasos',
          },
          repairs: {
            small: 'Un paso pequeño alarga el camino, pero entonces la pendiente aún no sería 0. Aquí el entrenamiento A ya ha llegado, solo que a otro valle.',
            best: 'El entrenamiento B usa el mismo modelo y ha llegado a 0,2. Así que existe un lugar más bajo, solo que A no lo ve.',
            worn: 'En esta regla el tamaño del paso es un número que tú eliges y no se gasta. Es el otro factor el que se ha hecho cero.',
          },
        },
        {
          prompt: 'Un entrenamiento se ha detenido con una pérdida de 1,4 y allí la pendiente es 0. Sabes que este modelo puede llegar a 0,3. ¿Qué puede cambiar el resultado?',
          hint: 'Pregúntale a cada opción: ¿le da al dial un paso distinto de cero?',
          options: {
            more: 'Muchos más pasos desde donde está',
            restart: 'Empezar de nuevo desde otro sitio',
            tiny: 'Un paso más pequeño desde donde está',
            nothing: 'Nada: una pendiente 0 indica la pérdida mínima',
          },
          repairs: {
            more: 'Cada uno de esos pasos es el tamaño del paso por 0. Mil ceros siguen siendo cero.',
            tiny: 'Un paso más pequeño por una pendiente 0 sigue dando 0. El dial no se mueve.',
            nothing: 'Una pendiente 0 dice que aquí el terreno es llano. No dice nada de los lugares más alejados.',
          },
        },
        {
          prompt: 'El dial parte justo de la cima redondeada de una colina situada entre dos valles. El valle de la izquierda es más hondo. ¿Qué hace el descenso de gradiente?',
          hint: 'La regla solo mira la pendiente bajo el dial. ¿Cuánto vale en la mismísima cima?',
          options: {
            deep: 'Va a la izquierda, al valle más hondo',
            near: 'Va al valle más cercano',
            random: 'Elige un lado al azar',
            stays: 'Se queda en la cima',
          },
          repairs: {
            deep: 'La regla no sabe que existe un valle más hondo. Conoce la pendiente aquí, y aquí es 0.',
            near: 'Para elegir el valle más cercano habría que ver los dos. La regla solo conoce la pendiente aquí, que es 0.',
            random: 'En la regla no hay nada de azar: posición anterior menos tamaño del paso por pendiente. Con pendiente 0, la posición no cambia.',
          },
        },
      ],
    },
    plateau: {
      title: 'Una larga meseta',
      versions: [
        {
          prompt: 'En una meseta ancha la pendiente es 0,002 en todas partes y el tamaño del paso es 0,5. El borde de la meseta está cuesta abajo, a una distancia de 3. ¿Cuántos pasos necesita el descenso de gradiente para llegar a él?',
          hint: 'Primero calcula cuánto mueve el dial un solo paso. Luego mira cuántos pasos así caben en la distancia.',
          repairs: {
            'slope-forgotten': 'Esto sería cierto si cada paso midiera 0,5. El paso también se multiplica por la pendiente, que aquí es diminuta.',
            'size-forgotten': 'Esto sería cierto si cada paso midiera 0,002. La pendiente aún se multiplica por el tamaño del paso: un paso mide 0,001.',
          },
        },
        {
          prompt: 'En una meseta ancha la pendiente es 0,001 en todas partes y el tamaño del paso es 0,1. El borde de la meseta está cuesta abajo, a una distancia de 5. ¿Cuántos pasos necesita el descenso de gradiente para llegar a él?',
          hint: 'Primero calcula cuánto mueve el dial un solo paso. Luego mira cuántos pasos así caben en la distancia.',
          repairs: {
            'slope-forgotten': 'Esto sería cierto si cada paso midiera 0,1. El paso también se multiplica por la pendiente, que aquí es diminuta.',
            'size-forgotten': 'Esto sería cierto si cada paso midiera 0,001. La pendiente aún se multiplica por el tamaño del paso: un paso mide 0,0001.',
          },
        },
        {
          prompt: 'En una meseta ancha la pendiente es 0,01 en todas partes y el tamaño del paso es 0,2. El borde de la meseta está cuesta abajo, a una distancia de 4. ¿Cuántos pasos necesita el descenso de gradiente para llegar a él?',
          hint: 'Primero calcula cuánto mueve el dial un solo paso. Luego mira cuántos pasos así caben en la distancia.',
          repairs: {
            'slope-forgotten': 'Esto sería cierto si cada paso midiera 0,2. El paso también se multiplica por la pendiente, que aquí es diminuta.',
            'size-forgotten': 'Esto sería cierto si cada paso midiera 0,01. La pendiente aún se multiplica por el tamaño del paso: un paso mide 0,002.',
          },
        },
        {
          prompt: 'En una meseta ancha la pendiente es 0,004 en todas partes y el tamaño del paso es 0,5. El borde de la meseta está cuesta abajo, a una distancia de 1. ¿Cuántos pasos necesita el descenso de gradiente para llegar a él?',
          hint: 'Primero calcula cuánto mueve el dial un solo paso. Luego mira cuántos pasos así caben en la distancia.',
          repairs: {
            'slope-forgotten': 'Esto sería cierto si cada paso midiera 0,5. El paso también se multiplica por la pendiente, que aquí es diminuta.',
            'size-forgotten': 'Esto sería cierto si cada paso midiera 0,004. La pendiente aún se multiplica por el tamaño del paso: un paso mide 0,002.',
          },
        },
      ],
    },
  },
}

export default text

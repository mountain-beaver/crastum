// The Brazilian Portuguese texts of the seven packs that came before the lesson series: every
// version of every task. Same shape as ready.ru.ts.
import type { PackText, VersionText } from './types'

const task = (title: string, ...versions: VersionText[]) => ({ title, versions })

export const READY_PTBR: Readonly<Record<string, PackText>> = {
  'atlas.sine': {
    rev: 1,
    title: 'Seno e o círculo trigonométrico',
    tasks: {
      'highest-point': task('Encontre o ponto mais alto', {
        table: { caption: 'Altura do ponto no círculo trigonométrico em alguns ângulos', columns: ['ângulo (graus)', 'altura (seno)'] },
        prompt: 'Arraste o ponto pelo círculo trigonométrico até onde a altura dele acima do eixo horizontal é a maior.',
        hint: 'A altura do ponto é o seno dele. Em que lugar do círculo o ponto está mais alto?',
        repairs: { 'largest-angle-highest': 'A altura depende de onde o ponto está, não do tamanho do ângulo: em 360 graus o ponto está de volta onde começou.' },
      }),
      'sine-30': task('Leia o seno de 30 graus', {
        table: { caption: 'Altura do ponto a cada quarto de volta', columns: ['ângulo (graus)', 'altura (seno)'] },
        prompt: 'O ponto está em 30 graus. Qual é a altura dele, sin 30°?',
        hint: 'No triângulo retângulo abaixo do ponto, o lado oposto a um ângulo de 30 graus é metade do raio.',
        repairs: { 'cosine-for-sine': 'O seno é a altura vertical do ponto. A distância horizontal até o centro é o cosseno.' },
      }),
      'sign-210': task('Sinal abaixo do eixo', {
        prompt: 'Em 210 graus o ponto está abaixo do eixo horizontal, à esquerda. Qual é o sinal de sin 210°?',
        hint: 'O seno é uma altura. Qual é o sinal de uma altura abaixo do eixo horizontal?',
        options: { pos: 'Positivo', neg: 'Negativo', zero: 'Zero' },
        repairs: { 'quadrant-sign': 'Abaixo do eixo horizontal toda altura é negativa, não importa de que lado do círculo o ponto esteja.' },
      }),
      'sine-210': task('Seno de 210 graus', {
        prompt: 'Quanto é sin 210°?',
        hint: '210 graus é 30 graus além da meia volta: a altura tem o tamanho de sin 30° e o sinal da metade de baixo.',
        repairs: { 'quadrant-sign': 'O tamanho está certo, mas o ponto está abaixo do eixo horizontal, então a altura é negativa.' },
      }),
      'same-sine': task('Ângulos com a mesma altura', {
        prompt: 'Marque todos os ângulos cujo seno é igual a sin 30°.',
        hint: 'Reflita o ponto de 30 graus em relação ao eixo vertical e some voltas completas.',
        repairs: { 'reflect-across-horizontal-axis': 'Refletir em relação ao eixo horizontal inverte o sinal da altura. Refletir em relação ao eixo vertical (180° menos o ângulo) mantém o sinal.' },
      }),
      'full-turn': task('Depois de uma volta completa', {
        prompt: 'Verdadeiro ou falso: sin 360° é igual a sin 0°.',
        hint: 'Onde o ponto está depois de uma volta completa?',
        repairs: { 'largest-angle-highest': 'Depois de uma volta completa o ponto está de volta onde começou, então a altura é a mesma.' },
      }),
    },
  },
  'atlas.slope': {
    rev: 2,
    title: 'Inclinação de uma reta',
    tasks: {
      'rise-over-run': task('Inclinação a partir de dois pontos', {
        // Only revision 1 has the table: a session begun with it still shows it.
        table: { caption: 'Dois pontos da reta', columns: ['x', 'y'] },
        prompt: 'Uma reta passa por (1, 2) e (3, 6). Qual é a inclinação dela?',
        hint: 'A inclinação é quanto y muda a cada unidade que x muda.',
        repairs: { 'run-over-rise': 'A inclinação é a variação de y dividida pela variação de x.' },
      }, { prompt: 'Uma reta passa por (1, 3) e (3, 11). Qual é a inclinação dela?', hint: 'A inclinação é quanto y muda a cada unidade que x muda.', repairs: { 'run-over-rise': 'A inclinação é a variação de y dividida pela variação de x.' } }, { prompt: 'Uma reta passa por (2, 4) e (5, 19). Qual é a inclinação dela?', hint: 'A inclinação é quanto y muda a cada unidade que x muda.', repairs: { 'run-over-rise': 'A inclinação é a variação de y dividida pela variação de x.' } }),
      'set-line': task('Ajuste a reta', {
        table: { caption: 'Pontos da reta inicial y = 0', columns: ['x', 'y'] },
        prompt: 'Ajuste a reta y = 2x + 1.',
        hint: 'Em y = mx + b, m é a inclinação e b indica onde a reta corta o eixo y.',
        repairs: { 'slope-intercept-swap': 'O número que multiplica x é a inclinação; o número somado sozinho indica onde a reta corta o eixo y.' },
      }, { prompt: 'Ajuste a reta y = −x + 2.', hint: 'Em y = mx + b, m é a inclinação e b indica onde a reta corta o eixo y.', repairs: { 'slope-intercept-swap': 'O número que multiplica x é a inclinação; o número somado sozinho indica onde a reta corta o eixo y.' } }, { prompt: 'Ajuste a reta y = 3x − 2.', hint: 'Em y = mx + b, m é a inclinação e b indica onde a reta corta o eixo y.', repairs: { 'slope-intercept-swap': 'O número que multiplica x é a inclinação; o número somado sozinho indica onde a reta corta o eixo y.' } }),
      'fastest-rise': task('Compare as inclinações', {
        prompt: 'Qual reta sobe mais rápido da esquerda para a direita?',
        hint: 'Compare os números que multiplicam x, não os números somados.',
        repairs: { 'intercept-as-slope': 'O número somado só desloca a reta para cima ou para baixo; o quanto ela é íngreme vem do número que multiplica x.' },
      }, { prompt: 'Três retas: y = 4x − 2, y = x + 7, y = 2x + 3. Qual sobe mais rápido da esquerda para a direita?', hint: 'Compare os números que multiplicam x, não os números somados.', repairs: { 'intercept-as-slope': 'O número somado só desloca a reta para cima ou para baixo; o quanto ela é íngreme vem do número que multiplica x.' } }, { prompt: 'Três retas: y = x + 6, y = 0.5x + 9, y = 3x − 4. Qual sobe mais rápido da esquerda para a direita?', hint: 'Compare os números que multiplicam x, não os números somados.', repairs: { 'intercept-as-slope': 'O número somado só desloca a reta para cima ou para baixo; o quanto ela é íngreme vem do número que multiplica x.' } }),
      horizontal: task('Uma reta deitada', {
        prompt: 'Verdadeiro ou falso: a reta y = 4 tem inclinação 0.',
        hint: 'Quanto y muda quando x aumenta em um?',
        repairs: { 'horizontal-undefined': 'Uma reta horizontal nunca sobe: variação zero dividida por qualquer variação de x é 0. A reta com inclinação indefinida é a vertical.' },
      }, { prompt: 'Verdadeiro ou falso: a reta y = −2 tem inclinação −2.', hint: 'Quanto y muda quando x aumenta em um?', repairs: { 'constant-as-slope': 'Uma reta horizontal nunca sobe: y não muda quando x muda.' } }, { prompt: 'Verdadeiro ou falso: a reta y = 7 não tem inclinação, porque ela é indefinida.', hint: 'Quanto y muda quando x aumenta em um?', repairs: { 'horizontal-undefined': 'Uma reta horizontal nunca sobe: y não muda quando x muda.' } }),
      'write-line': task('Escreva a reta', {
        prompt: 'Escreva a reta que passa por (0, 1) com inclinação 3, como uma expressão em x.',
        hint: 'Comece com a inclinação vezes x e depois some o valor em que a reta corta o eixo y.',
        repairs: { 'slope-intercept-swap': 'A inclinação multiplica x; o ponto (0, 1) dá o número somado sozinho.' },
      }, { prompt: 'Escreva a reta que passa por (0, −2) com inclinação 4, como uma expressão em x.', hint: 'Comece com a inclinação vezes x e depois some o valor em que a reta corta o eixo y.', repairs: { 'slope-intercept-swap': 'A inclinação multiplica x; o ponto (0, −2) dá o número somado sozinho.' } }, { prompt: 'Escreva a reta que passa por (0, 5) com inclinação −3, como uma expressão em x.', hint: 'Comece com a inclinação vezes x e depois some o valor em que a reta corta o eixo y.', repairs: { 'slope-intercept-swap': 'A inclinação multiplica x; o ponto (0, 5) dá o número somado sozinho.' } }),
    },
  },
  'atlas.ohm': {
    rev: 1,
    title: 'Lei de Ohm',
    tasks: {
      'set-current': task('Ajuste a corrente', {
        table: { caption: 'Corrente no resistor de 4 Ω', columns: ['tensão (V)', 'corrente (A)'] },
        prompt: 'O resistor tem 4 Ω. Ajuste a tensão para que passe uma corrente de 3 A.',
        hint: 'Cada ampere através de 4 Ω precisa de 4 volts.',
        repairs: { 'current-equals-voltage': 'Tensão e corrente são grandezas diferentes: a tensão necessária é a corrente vezes a resistência.' },
      }),
      current: task('Calcule a corrente', {
        prompt: 'Uma tensão de 12 V é aplicada a um resistor de 4 Ω. Que corrente passa?',
        hint: 'A corrente é a tensão dividida pela resistência.',
        unit: 'A',
        repairs: { 'multiply-instead-of-divide': 'I = U / R: divida a tensão pela resistência.' },
      }),
      resistance: task('Calcule a resistência', {
        prompt: 'Uma bateria de 9 V faz passar uma corrente de 0,5 A por um resistor. Qual é a resistência dele?',
        hint: 'Isole R em U = I · R.',
        unit: 'Ω',
        repairs: { 'multiply-instead-of-divide': 'R = U / I: divida a tensão pela corrente.' },
      }),
      'double-voltage': task('Dobre a tensão', {
        prompt: 'A resistência continua a mesma e a tensão dobra. O que acontece com a corrente?',
        hint: 'Com resistência fixa, a corrente é proporcional à tensão.',
        options: { doubles: 'Dobra', halves: 'Cai pela metade', same: 'Continua igual' },
        repairs: { 'inverse-proportion': 'Com R fixo, I = U / R cresce na mesma proporção que U.' },
      }),
      'ohm-expr': task('Escreva a lei', {
        prompt: 'Escreva a corrente I em amperes como uma expressão na tensão U para um resistor de 4 Ω.',
        hint: 'A corrente é a tensão dividida pela resistência.',
        repairs: { 'multiply-instead-of-divide': 'Divida a tensão pela resistência em vez de multiplicar.' },
      }),
    },
  },
  'atlas.binary-search': {
    rev: 2,
    title: 'Busca binária',
    tasks: {
      'halve-to-four': task('Divida até sobrar quatro', {
        table: { caption: 'Itens que sobram ao dividir 64 itens ao meio', columns: ['divisões', 'itens restantes'] },
        prompt: 'Comece com 64 itens ordenados. Ajuste o número de divisões ao meio que deixa 4 itens.',
        hint: 'Cada divisão mantém metade do que sobrou.',
        repairs: { 'off-by-one': 'Conte os passos, não os números: de 64 para 32 é o primeiro passo. Continue daí.' },
      }),
      'halvings-1024': task('Divisões para 1024 itens', {
        prompt: 'Quantas vezes é preciso dividir 1024 itens ordenados ao meio até sobrar um único item?',
        hint: 'Escreva 1024 como potência de dois.',
        repairs: { 'linear-thinking': 'Cada passo descarta metade do que resta: conte as divisões por dois, não os itens removidos. Escreva 1024 como produto de fatores 2 e conte-os.' },
      }),
      'sorted-required': task('O que a busca binária exige', {
        prompt: 'Verdadeiro ou falso: a busca binária encontra um item em uma lista desordenada.',
        hint: 'Como saber qual metade descartar?',
        repairs: { 'sorted-precondition': 'Descartar metade da lista só funciona quando a ordem mostra em qual metade o número procurado não pode estar.' },
      }),
      'next-half': task('Qual metade agora', {
        prompt: 'Você procura 37 na lista ordenada 3, 8, 15, 22, 37, 41, 56. O item do meio é 22. Onde procurar em seguida?',
        hint: 'O número procurado é maior ou menor que o item do meio?',
        options: { left: 'Na metade esquerda', right: 'Na metade direita', restart: 'Desde o primeiro item de novo' },
        repairs: { 'direction-of-search': 'A lista está em ordem crescente: um número maior que o item do meio fica à direita dele.' },
      }),
      'one-step': task('Um passo, na ordem', {
        prompt: 'Coloque em ordem as partes de um passo da busca binária.',
        hint: 'Só dá para descartar uma metade depois de saber como o item do meio se compara com o procurado.',
        options: { middle: 'Pegar o item do meio', compare: 'Compará-lo com o procurado', discard: 'Descartar a metade que não pode conter o procurado', repeat: 'Repetir na metade que sobrou' },
        repairs: { 'discard-before-compare': 'Só se sabe qual metade descartar depois de comparar o item do meio com o procurado.' },
      }),
      'items-left-expr': task('Itens após n divisões', {
        prompt: 'Escreva o número de itens que sobram após n divisões ao meio de 64 itens, como uma expressão em n.',
        hint: 'Cada divisão ao meio divide por 2 mais uma vez.',
        repairs: { 'linear-thinking': 'Dividir ao meio divide por 2 o que sobrou a cada vez; não subtrai sempre a mesma quantidade.' },
      }),
    },
  },
  'atlas.harmonic': {
    rev: 1,
    title: 'Movimento harmônico',
    tasks: {
      'centre-moving-down': task('Pelo centro, descendo', {
        table: { caption: 'Elongação como fração da amplitude em um ciclo', columns: ['fase (graus)', 'elongação / amplitude'] },
        prompt: 'A elongação do bloco é a amplitude vezes o seno da fase. Ajuste a fase em que o bloco passa pelo centro descendo.',
        hint: 'No centro a elongação é zero. Ela está prestes a aumentar ou a diminuir?',
        repairs: { 'direction-at-centre': 'O bloco passa pelo centro duas vezes por ciclo. Veja se a elongação está prestes a ficar positiva ou negativa.' },
      }),
      period: task('Período pela contagem', {
        prompt: 'Um bloco preso a uma mola faz 5 oscilações completas em 10 segundos. Qual é o período?',
        hint: 'O período é o tempo de uma oscilação completa.',
        unit: 's',
        repairs: { 'period-frequency-swap': 'Divida o tempo total pelo número de oscilações, e não o contrário.' },
      }),
      frequency: task('Frequência a partir do período', {
        prompt: 'Uma oscilação tem período de 0,25 segundo. Qual é a frequência?',
        hint: 'A frequência conta as oscilações por segundo.',
        unit: 'Hz',
        repairs: { 'period-frequency-swap': 'A frequência é um dividido pelo período: quantos períodos cabem em um segundo.' },
      }),
      'fastest-point': task('Onde é mais rápido', {
        table: { caption: 'Elongação em um ciclo (fase em radianos)', columns: ['fase (radianos)', 'elongação / amplitude'] },
        prompt: 'Onde o bloco se move mais rápido?',
        hint: 'Veja onde a curva da elongação é mais íngreme.',
        options: { centre: 'No centro', ends: 'Nos extremos', between: 'No meio do caminho entre o centro e um extremo' },
        repairs: { 'speed-at-extremes': 'No extremo o bloco para por um instante; ele ganha velocidade até chegar ao centro.' },
      }),
      'amplitude-period': task('Mais amplitude, mesmo ritmo', {
        prompt: 'Verdadeiro ou falso: dobrar a amplitude de um bloco em uma mola ideal dobra o período.',
        hint: 'De que depende o período de uma mola ideal?',
        repairs: { 'amplitude-changes-period': 'Em uma mola ideal o período depende só da massa e da constante elástica, não do quanto ela oscila.' },
      }),
      'write-motion': task('Escreva o movimento', {
        prompt: 'Um bloco começa no centro subindo, com amplitude de 3 cm e período de 2 s. Escreva a elongação em centímetros como uma expressão em t (segundos).',
        hint: 'Use a amplitude vezes sin(ω t), com ω igual a 2π dividido pelo período.',
        repairs: { 'omega-from-period': 'Dentro do seno use 2π dividido pelo período: 2π / 2 s dá π por segundo, não 2.' },
      }),
    },
  },
  'atlas.parabola': {
    rev: 2,
    title: 'Deslocando uma parábola',
    tasks: {
      'shift-right-down': task('Mova o vértice', {
        table: { caption: 'Pontos de y = x²', columns: ['x', 'y'] },
        prompt: 'Comece em y = x². Mova o vértice duas unidades para a direita e uma para baixo. Não mude a abertura.',
        hint: 'Em y = a(x − h)² + k o vértice fica em (h, k).',
        repairs: { 'sign-of-h': 'Dentro dos parênteses o sinal se inverte: (x − 2)² é zero em x = 2, então a curva vai para a direita.' },
      }, { prompt: 'Comece em y = x². Mova o vértice duas unidades para a esquerda e uma unidade para cima. Não mude a abertura.', hint: 'Em y = a(x − h)² + k o vértice fica em (h, k).', repairs: { 'sign-of-h': 'Dentro dos parênteses o sinal se inverte: ache o x que zera os parênteses.' } }, { prompt: 'Comece em y = x². Mova o vértice três unidades para a direita e duas unidades para baixo. Não mude a abertura.', hint: 'Em y = a(x − h)² + k o vértice fica em (h, k).', repairs: { 'sign-of-h': 'Dentro dos parênteses o sinal se inverte: ache o x que zera os parênteses.' } }),
      'vertex-x': task('Leia o vértice', {
        prompt: 'Em y = (x − 3)² + 1, qual é a coordenada x do vértice?',
        hint: 'O quadrado é o menor possível, zero, onde os parênteses valem zero.',
        repairs: { 'sign-of-h': 'O termo (x − 3) é zero em x = 3, não em x = −3.' },
      }, { prompt: 'Em y = (x + 4)² − 2, qual é a coordenada x do vértice?', hint: 'O quadrado é o menor possível, zero, onde os parênteses valem zero.', repairs: { 'sign-of-h': 'Dentro dos parênteses o sinal se inverte: ache o x que zera os parênteses.' } }, { prompt: 'Em y = (x − 5)² + 4, qual é a coordenada x do vértice?', hint: 'O quadrado é o menor possível, zero, onde os parênteses valem zero.', repairs: { 'sign-of-h': 'Dentro dos parênteses o sinal se inverte: ache o x que zera os parênteses.' } }),
      'value-at-4': task('Calcule na curva deslocada', {
        prompt: 'Em y = (x − 2)² − 1, quanto vale y em x = 4?',
        hint: 'Calcule de dentro para fora: primeiro os parênteses, depois o quadrado, depois o deslocamento.',
        repairs: { 'sign-of-h': 'Subtraia dentro dos parênteses: 4 − 2, não 4 + 2.', 'forgot-square': 'Eleve os parênteses ao quadrado antes de subtrair o deslocamento.' },
      }, { prompt: 'Em y = (x − 1)² − 3, quanto vale y em x = 5?', hint: 'Calcule de dentro para fora: primeiro os parênteses, depois o quadrado, depois o deslocamento.', repairs: { 'sign-of-h': 'Coloque o número no lugar de x e mantenha o sinal dentro dos parênteses.', 'forgot-square': 'Eleve primeiro os parênteses ao quadrado e depois use o número de fora.' } }, { prompt: 'Em y = (x − 3)² + 2, quanto vale y em x = 7?', hint: 'Calcule de dentro para fora: primeiro os parênteses, depois o quadrado, depois o deslocamento.', repairs: { 'sign-of-h': 'Coloque o número no lugar de x e mantenha o sinal dentro dos parênteses.', 'forgot-square': 'Eleve primeiro os parênteses ao quadrado e depois use o número de fora.' } }),
      'turn-over': task('Vire de cabeça para baixo', {
        prompt: 'Que mudança vira y = x² de cabeça para baixo sem mover o vértice?',
        hint: 'Que número multiplica o quadrado inteiro?',
        options: { 'neg-a': 'Tornar a negativo', 'neg-h': 'Tornar h negativo', 'neg-k': 'Tornar k negativo' },
        repairs: { 'k-flips': 'k move a curva para cima ou para baixo. Só o sinal de a decide se a concavidade fica para cima ou para baixo.' },
      }, { prompt: 'Qual destas parábolas tem a concavidade para baixo?\ny = (x − 2)² + 1\ny = −(x + 3)² + 4\ny = x² − 5', hint: 'Que número multiplica o quadrado inteiro?', repairs: { 'k-flips': 'O número depois do quadrado move a curva para cima ou para baixo. Olhe o sinal antes do quadrado.', 'minus-inside': 'Um menos dentro dos parênteses move a curva para o lado. Ele não a vira.' } }, { prompt: 'Qual destas parábolas tem a concavidade para baixo?\ny = −x² + 6\ny = x² − 4\ny = (x − 1)² + 2', hint: 'Que número multiplica o quadrado inteiro?', repairs: { 'k-flips': 'O número depois do quadrado move a curva para cima ou para baixo. Olhe o sinal antes do quadrado.', 'minus-inside': 'Um menos dentro dos parênteses move a curva para o lado. Ele não a vira.' } }),
      'write-shifted': task('Escreva a curva deslocada', {
        table: { caption: 'A curva inicial y = x²', columns: ['x', 'y'] },
        prompt: 'Escreva y para a curva y = x² movida duas unidades para a direita e uma para baixo, como uma expressão em x.',
        hint: 'Troque x por (x − h) e some k.',
        repairs: { 'sign-of-h': 'Mover 2 para a direita significa (x − 2): a curva alcança a altura do antigo vértice quando x − 2 = 0.' },
      }, { prompt: 'Escreva y para a curva y = x² movida três unidades para a esquerda e duas unidades para cima, como uma expressão em x.', hint: 'Troque x por (x − h) e some k.', repairs: { 'sign-of-h': 'Dentro dos parênteses o sinal se inverte: ache o x que zera os parênteses.' } }, { prompt: 'Escreva y para a curva y = x² movida uma unidade para a direita e três unidades para cima, como uma expressão em x.', hint: 'Troque x por (x − h) e some k.', repairs: { 'sign-of-h': 'Dentro dos parênteses o sinal se inverte: ache o x que zera os parênteses.' } }),
    },
  },
  'atlas.powers-of-two': {
    rev: 2,
    title: 'Potências de dois',
    tasks: {
      'bits-for-32': task('Bits para 32 combinações', {
        table: { caption: 'Combinações de n bits', columns: ['bits', 'combinações'] },
        prompt: 'Ajuste o número de bits que dá exatamente 32 combinações diferentes.',
        hint: 'Cada bit a mais dobra o número de combinações.',
        repairs: { 'off-by-one': 'Conte as duplicações a partir de 1: a primeira dá 2, a segunda 4. Continue daí.' },
      }),
      'byte-values': task('Valores de um byte', {
        prompt: 'Quantos valores diferentes 8 bits podem guardar?',
        hint: 'Multiplique 2 por ele mesmo, uma vez para cada bit.',
        repairs: {
          'multiply-instead-of-power': '8 bits não dão 2 × 8: cada bit dobra a quantidade, então o 2 é multiplicado por ele mesmo 8 vezes.',
          'largest-value-for-count': '255 é o maior valor; contando também o 0, há um valor a mais.',
        },
      }),
      'add-a-bit': task('Um bit a mais', {
        prompt: 'Acrescentar um bit a um código…',
        hint: 'Cada combinação antiga agora pode terminar em 0 ou em 1.',
        options: { doubles: 'dobra o número de combinações', 'plus-one': 'acrescenta uma combinação', 'plus-two': 'acrescenta duas combinações' },
        repairs: { 'linear-growth': 'Cada combinação antiga aparece duas vezes, uma terminando em 0 e outra em 1, então a quantidade dobra.' },
      }),
      'two-to-ten': task('Dois à décima', {
        prompt: 'Quanto é 2^10?',
        hint: 'Parta de 2^8 = 256 e dobre duas vezes.',
        repairs: {
          'multiply-instead-of-power': '2^10 significa dez fatores 2 multiplicados entre si, não 2 × 10.',
          'decimal-kilo': '2^10 é próximo de mil, mas não é mil: multiplique os fatores 2.',
        },
      }),
      'order-powers': task('Ordene as potências', {
        prompt: 'Coloque estes números em ordem, do menor para o maior.',
        hint: 'Escreva cada um como um produto e compare.',
        repairs: { 'base-exponent-swap': '2³ significa 2 × 2 × 2 = 8, enquanto 3² significa 3 × 3 = 9: a base é multiplicada, o expoente conta os fatores.' },
      }),
      'zero-exponent': task('Zero bits', {
        prompt: 'Verdadeiro ou falso: 2⁰ = 0.',
        hint: 'Tirar um bit reduz à metade o número de combinações. Divida 2¹ ao meio.',
        repairs: { 'zero-exponent': 'Descer um passo a partir de 2¹ = 2 divide ao meio, então 2⁰ = 1: zero bits ainda permitem uma combinação, o código vazio.' },
      }),
      'count-expr': task('Combinações de n bits', {
        prompt: 'Escreva o número de combinações de n bits, como uma expressão em n.',
        hint: 'Cada bit multiplica a quantidade por 2.',
        repairs: { 'multiply-instead-of-power': 'Os bits multiplicam a quantidade por 2 várias vezes; 2 × n só soma 2 por bit.' },
      }),
    },
  },
  'atlas.solids': {
    rev: 2,
    title: 'Laboratório de sólidos: cilindro e cone',
    tasks: {
      'cylinder-volume': task('Volume de um cilindro', { table: { caption: 'Área do corte em várias alturas', columns: ['altura do corte (%)', 'área / π (cm²)'] }, prompt: 'O cilindro tem raio 3 cm e altura 6 cm. O volume é um múltiplo de π cm³. Que múltiplo?', hint: 'Cada corte horizontal de um cilindro é o círculo da base, de área πr². Empilhe essa área por toda a altura.', repairs: { 'radius-not-squared': 'A área da base é π vezes o raio ao quadrado: 3 × 3 = 9, não 3.' } }),
      'predict-cone': task('Preveja o cone', { prompt: 'Troque o cilindro por um cone com a mesma base e a mesma altura. O que acontece com o volume?', hint: 'Olhe as áreas dos cortes de um cone: elas diminuem em direção à ponta, e mais rápido que em linha reta.', options: { same: 'Fica igual', half: 'Cai pela metade', third: 'Cai para um terço' }, repairs: { 'cone-half-cylinder': 'O raio do corte diminui em linha reta, mas a área do corte diminui com o quadrado dele, então o cone fica com menos da metade: um terço.' } }),
      'cone-volume': task('Volume de um cone', { table: { caption: 'Área do corte em várias alturas', columns: ['altura do corte (%)', 'área / π (cm²)'] }, prompt: 'O cone tem raio 3 cm e altura 6 cm. O volume é um múltiplo de π cm³. Que múltiplo?', hint: 'Um cone comporta um terço do cilindro com a mesma base e altura.', repairs: { 'cone-half-cylinder': 'A metade do cilindro seria 27. As áreas dos cortes diminuem com o quadrado da altura que resta, então o cone comporta um terço do cilindro.', 'cone-as-cylinder': '54 é o cilindro com a mesma base e altura. O cone se estreita até um ponto, então comporta menos.' } }),
      'cone-slice': task('Corte na metade da altura', { table: { caption: 'Área do corte em várias alturas', columns: ['altura do corte (%)', 'área / π (cm²)'] }, prompt: 'Um cone tem raio 4 cm e altura 8 cm. Corte-o na horizontal na metade da altura. O corte é um círculo cuja área é um múltiplo de π cm². Que múltiplo?', hint: 'Na metade da altura, o raio do corte é metade do raio da base. A área cresce com o quadrado do raio.', repairs: { 'area-scales-linearly': 'Metade do raio dá um quarto da área, não a metade.' } }),
      'cone-formula': task('Escreva o volume do cone', { prompt: 'Escreva o volume de um cone dividido por π, como uma expressão no raio r e na altura h.', hint: 'Comece pelo cilindro, r²h, e tome a fração que um cone conserva.', repairs: { 'cone-half-cylinder': 'Um cone conserva um terço do cilindro r²h, não a metade.', 'radius-not-squared': 'A área da base cresce com o quadrado do raio: r², não r.' } }),
    },
  },
}

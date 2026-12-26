// Brazilian Portuguese texts of packs/lessons/derivative.json: by task id, version, option key and misconception tag.
import type { PackText } from '../types'

const text: PackText = {
  rev: 1,
  title: 'A derivada como inclinação',
  tasks: {
    average: {
      title: 'Velocidade entre dois instantes',
      versions: [
        {
          prompt: 'Uma bolinha desce uma rampa: em t segundos, ela percorre t² metros. Qual é a velocidade média dela entre o segundo 1 e o segundo 4?',
          hint: 'A velocidade média é a distância percorrida no intervalo dividida pelo tempo que passou no intervalo.',
          repairs: {
            'not-divided': 'Esses são os metros percorridos no intervalo. Velocidade é metro por segundo, então divida os metros pelos segundos que passaram.',
            'from-start': 'Essa é a velocidade média desde o começo. A pergunta é só sobre o tempo a partir do segundo 1.',
            'wrong-time': 'Os metros estão certos, mas o percurso levou 3 s, e não 4 s.',
          },
        },
        {
          prompt: 'Uma bolinha desce uma rampa: em t segundos, ela percorre t² metros. Qual é a velocidade média dela entre o segundo 2 e o segundo 5?',
          hint: 'A velocidade média é a distância percorrida no intervalo dividida pelo tempo que passou no intervalo.',
          repairs: {
            'not-divided': 'Esses são os metros percorridos no intervalo. Velocidade é metro por segundo, então divida os metros pelos segundos que passaram.',
            'from-start': 'Essa é a velocidade média desde o começo. A pergunta é só sobre o tempo a partir do segundo 2.',
            'wrong-time': 'Os metros estão certos, mas o percurso levou 3 s, e não 5 s.',
          },
        },
        {
          prompt: 'Uma bolinha desce uma rampa: em t segundos, ela percorre t² metros. Qual é a velocidade média dela entre o segundo 3 e o segundo 5?',
          hint: 'A velocidade média é a distância percorrida no intervalo dividida pelo tempo que passou no intervalo.',
          repairs: {
            'not-divided': 'Esses são os metros percorridos no intervalo. Velocidade é metro por segundo, então divida os metros pelos segundos que passaram.',
            'from-start': 'Essa é a velocidade média desde o começo. A pergunta é só sobre o tempo a partir do segundo 3.',
            'wrong-time': 'Os metros estão certos, mas o percurso levou 2 s, e não 5 s.',
          },
        },
        {
          prompt: 'Uma bolinha desce uma rampa: em t segundos, ela percorre t² metros. Qual é a velocidade média dela entre o segundo 1 e o segundo 3?',
          hint: 'A velocidade média é a distância percorrida no intervalo dividida pelo tempo que passou no intervalo.',
          repairs: {
            'not-divided': 'Esses são os metros percorridos no intervalo. Velocidade é metro por segundo, então divida os metros pelos segundos que passaram.',
            'from-start': 'Essa é a velocidade média desde o começo. A pergunta é só sobre o tempo a partir do segundo 1.',
          },
        },
      ],
    },
    simplify: {
      title: 'Cancele o h',
      versions: [
        {
          prompt: 'Seja f(x) = x². Simplifique (f(3 + h) − f(3)) / h, com h diferente de 0. Escreva o resultado em função de h.',
          hint: 'Desenvolva o quadrado, subtraia e só depois divida cada termo por h.',
          repairs: {
            'h-dropped': 'É para esse valor que a inclinação caminha. Enquanto h não é 0, ainda há uma parcela com h: não a descarte.',
            'not-divided': 'Esse é o numerador. Os dois termos dele ainda precisam ser divididos por h.',
            'square-of-sum': 'O termo do meio se perdeu: (3 + h)² é 9 + 6h + h², e não 9 + h².',
          },
        },
        {
          prompt: 'Seja f(x) = x². Simplifique (f(5 + h) − f(5)) / h, com h diferente de 0. Escreva o resultado em função de h.',
          hint: 'Desenvolva o quadrado, subtraia e só depois divida cada termo por h.',
          repairs: {
            'h-dropped': 'É para esse valor que a inclinação caminha. Enquanto h não é 0, ainda há uma parcela com h: não a descarte.',
            'not-divided': 'Esse é o numerador. Os dois termos dele ainda precisam ser divididos por h.',
            'square-of-sum': 'O termo do meio se perdeu: (5 + h)² é 25 + 10h + h², e não 25 + h².',
          },
        },
        {
          prompt: 'Seja f(x) = 2x². Simplifique (f(1 + h) − f(1)) / h, com h diferente de 0. Escreva o resultado em função de h.',
          hint: 'Desenvolva o quadrado, subtraia e só depois divida cada termo por h.',
          repairs: {
            'h-dropped': 'É para esse valor que a inclinação caminha. Enquanto h não é 0, ainda há uma parcela com h: não a descarte.',
            'not-divided': 'Esse é o numerador. Os dois termos dele ainda precisam ser divididos por h.',
            'square-of-sum': 'O termo do meio se perdeu: 2(1 + h)² é 2 + 4h + 2h², e não 2 + 2h².',
          },
        },
        {
          prompt: 'Seja f(x) = x² + 7. Simplifique (f(4 + h) − f(4)) / h, com h diferente de 0. Escreva o resultado em função de h.',
          hint: 'Desenvolva o quadrado, subtraia e só depois divida cada termo por h.',
          repairs: {
            'h-dropped': 'É para esse valor que a inclinação caminha. Enquanto h não é 0, ainda há uma parcela com h: não a descarte.',
            'not-divided': 'Esse é o numerador. Os dois termos dele ainda precisam ser divididos por h.',
            'square-of-sum': 'O termo do meio se perdeu: (4 + h)² é 16 + 8h + h², e não 16 + h².',
          },
        },
      ],
    },
    'zero-over-zero': {
      title: 'Encontre o erro',
      versions: [
        {
          prompt: 'Uma bolinha percorre t² metros em t segundos. Davi quer a velocidade dela no segundo 3. Ele coloca h = 0 direto em (f(3 + h) − f(3)) / h, obtém 0/0 e escreve: a velocidade é 0. O que deu errado?',
          hint: '0/0 não é um número. O que precisa acontecer com h antes que ele possa encolher até zero?',
          options: {
            cancel: '0/0 não é resposta: primeiro se cancela h, depois ele encolhe',
            average: 'Ele devia ter dividido 9 metros por 3 segundos',
            none: 'Em um único instante não há velocidade, então não há o que achar',
            one: 'Ele devia ter usado h = 1, o menor passo',
          },
          repairs: {
            average: '9/3 = 3 m/s é a média desde o começo. A bolinha era mais lenta no início, então no segundo 3 ela está mais rápida que isso.',
            none: 'O velocímetro mostra, sim, um número a cada instante. É o valor para o qual tendem as velocidades médias quando o tempo entre as medidas encolhe.',
            one: 'h não precisa ser um número inteiro de segundos. Pode ser 0,1 ou 0,001, e quanto menor ele é, mais perto você chega.',
          },
        },
        {
          prompt: 'Uma bolinha percorre t² metros em t segundos. Para o segundo 5, Bia simplificou a inclinação para 10 + h, colocou h = 1 como o menor passo e escreveu: a velocidade é 11 m/s. O que deu errado?',
          hint: 'Experimente h = 0,1 e h = 0,01 em 10 + h. Para onde vão os valores?',
          options: {
            divide: '10 + h ainda precisava ser dividido por h',
            zero: 'h = 0 tinha que ser colocado logo no começo',
            limit: 'Não existe o menor h: 10 + h chega tão perto de 10 quanto se quiser',
            fine: 'Nada: 11 m/s está certo',
          },
          repairs: {
            divide: 'A divisão já foi feita: 10h + h² dividido por h é exatamente 10 + h.',
            zero: 'Logo no começo, h = 0 dá 0/0, que não diz nada. Por isso h é cancelado primeiro.',
            fine: '11 m/s é a média do segundo seguinte inteiro, e a bolinha continua acelerando. No próprio segundo 5, ela está mais lenta.',
          },
        },
        {
          prompt: 'Uma bolinha percorre t² metros em t segundos. Para achar a velocidade dela no segundo 5, Léo divide 25 metros por 5 segundos e obtém 5 m/s. O que deu errado?',
          hint: 'A bolinha andou com a mesma velocidade durante os cinco segundos?',
          options: {
            subtract: 'Ele devia ter subtraído: 25 − 5 = 20',
            average: '5 m/s é a média desde o começo, e a bolinha continua acelerando',
            none: 'Em um único instante, a velocidade é 0',
            fine: 'Nada: velocidade é distância dividida por tempo',
          },
          repairs: {
            subtract: 'Metros menos segundos não significa nada. Velocidade é uma distância dividida por um tempo, só que um tempo muito curto em torno do segundo 5.',
            none: 'Em um instante, a bolinha percorre 0 metro, mas em 0 segundo. Isso é 0/0, e não uma velocidade 0.',
            fine: 'Isso só funciona enquanto a velocidade não muda. Esta bolinha parte do repouso e percorre mais metros a cada segundo.',
          },
        },
      ],
    },
    'slope-graph': {
      title: 'Do gráfico à inclinação',
      versions: [
        {
          prompt: 'A água enche uma banheira: o nível sobe depressa, depois cada vez mais devagar e por fim fica parado. O que faz a derivada do nível?',
          hint: 'Esqueça a altura da água. Pergunte apenas com que rapidez o nível está mudando a cada momento.',
          options: {
            copy: 'Sobe e depois fica no seu maior valor',
            negative: 'Começa alta, cai e passa para baixo de zero',
            const: 'Fica sempre no mesmo valor, acima de zero',
            fall: 'Começa alta, cai até zero e fica em zero',
          },
          repairs: {
            copy: 'Isso é o próprio nível. A derivada mostra com que rapidez ele muda, e no fim ele não muda nada.',
            negative: 'Abaixo de zero significaria que a água está baixando. Ela só sobe mais devagar, então a derivada é pequena, mas não negativa.',
            const: 'Um valor fixo significaria que o nível sobe sempre com a mesma rapidez. Aqui a subida fica mais lenta.',
          },
        },
        {
          prompt: 'Uma bola é lançada para cima, na vertical, e apanhada de volta na mesma altura. O que faz a derivada da altura dela durante o voo?',
          hint: 'Pergunte onde a altura aumenta, onde fica parada por um instante e onde diminui.',
          options: {
            copy: 'Começa em zero, é máxima no topo e termina em zero',
            positive: 'Fica acima de zero, porque a altura nunca é negativa',
            cross: 'Começa acima de zero, zera no topo e termina abaixo de zero',
            vee: 'É grande nas duas pontas e nunca fica abaixo de zero',
          },
          repairs: {
            copy: 'Isso é a própria altura. No topo a bola para por um instante, então ali a derivada é 0.',
            positive: 'O sinal da derivada não fala da altura. Fala do sentido do movimento: na descida, a altura diminui.',
            vee: 'Essa é a rapidez da bola, sem o sentido. Na descida a altura diminui, então a derivada é negativa.',
          },
        },
        {
          prompt: 'Um balão desce: depressa no começo, depois cada vez mais devagar e, por fim, fica pousado no chão. O que faz a derivada da altura dele?',
          hint: 'Enquanto a altura diminui, que sinal tem a derivada? E quanto ela vale quando nada muda?',
          options: {
            climb: 'Começa abaixo de zero, sobe até zero e fica ali',
            copy: 'Começa alta, cai e fica em zero',
            more: 'Começa em zero e desce cada vez mais',
            const: 'Fica sempre no mesmo valor, abaixo de zero',
          },
          repairs: {
            copy: 'Isso é a própria altura. Enquanto o balão desce, a altura diminui, então a derivada fica abaixo de zero.',
            more: 'Isso seria um balão que cai cada vez mais depressa. Este vai freando, então a derivada volta para zero.',
            const: 'Um valor fixo significaria que ele desce o tempo todo com a mesma rapidez. Aqui ele vai freando.',
          },
        },
      ],
    },
    nearby: {
      title: 'Um pouco mais adiante',
      versions: [
        {
          prompt: 'Às 14h00, um celular está com 80% de carga, e a derivada da carga é −12% por hora. Quanto resta às 14h10, se essa taxa quase não mudar?',
          hint: 'A derivada diz quanto a grandeza muda em uma unidade de tempo. Descubra que fração dessa unidade já passou.',
          repairs: {
            'whole-unit': 'Essa é a carga depois de uma hora inteira. Só se passaram 10 minutos, um sexto dela.',
            'wrong-sign': 'A derivada é negativa: a carga diminui, não aumenta.',
            'units-mixed': '12 é a variação em uma hora, não em um minuto. 10 minutos são um sexto de hora.',
          },
        },
        {
          prompt: 'Uma xícara de chá está a 70 °C, e a derivada da temperatura é −3 °C por minuto. Qual será a temperatura depois de 20 segundos, se essa taxa quase não mudar?',
          hint: 'A derivada diz quanto a grandeza muda em uma unidade de tempo. Descubra que fração dessa unidade já passou.',
          repairs: {
            'whole-unit': 'Essa é a temperatura depois de um minuto inteiro. Só se passaram 20 segundos, um terço dele.',
            'wrong-sign': 'A derivada é negativa: o chá esfria.',
            'units-mixed': '3 é a variação em um minuto, não em um segundo. 20 segundos são um terço de minuto.',
          },
        },
        {
          prompt: 'Um tanque contém 200 litros, e a derivada do volume é 30 litros por hora. Quanto ele terá depois de 10 minutos, se essa taxa quase não mudar?',
          hint: 'A derivada diz quanto a grandeza muda em uma unidade de tempo. Descubra que fração dessa unidade já passou.',
          repairs: {
            'whole-unit': 'Esse é o volume depois de uma hora inteira. Só se passaram 10 minutos, um sexto dela.',
            'wrong-sign': 'A derivada é positiva: o tanque está enchendo.',
            'units-mixed': '30 é a variação em uma hora, não em um minuto. 10 minutos são um sexto de hora.',
          },
        },
        {
          prompt: 'Um avião está a 9000 metros de altura, e a derivada da altura é −600 metros por minuto. A que altura ele estará depois de 15 segundos, se essa taxa quase não mudar?',
          hint: 'A derivada diz quanto a grandeza muda em uma unidade de tempo. Descubra que fração dessa unidade já passou.',
          repairs: {
            'whole-unit': 'Essa é a altura depois de um minuto inteiro. Só se passaram 15 segundos, um quarto dele.',
            'wrong-sign': 'A derivada é negativa: o avião está descendo.',
            'units-mixed': '600 é a variação em um minuto, não em um segundo. 15 segundos são um quarto de minuto.',
          },
        },
      ],
    },
    corner: {
      title: 'Um bico no gráfico',
      versions: [
        {
          prompt: 'Um táxi cobra 5 reais pelos primeiros 3 km e depois 2 reais por cada km a mais. Qual é a derivada do preço exatamente em 3 km?',
          hint: 'Ache a inclinação um pouco à esquerda desse ponto e um pouco à direita. Elas são iguais?',
          options: {
            mean: 'É 1, o meio do caminho entre 0 e 2',
            none: 'Não existe: 0 à esquerda, 2 à direita',
            right: 'É 2, porque o taxímetro já começou a rodar',
            left: 'É 0, porque o preço ainda é de 5 reais',
          },
          repairs: {
            mean: 'Nenhuma reta de inclinação 1 acompanha este gráfico, de nenhum dos lados. A média de duas inclinações não é a inclinação da curva.',
            right: '2 vale logo depois de 3 km. Chegando pelo outro lado, você obtém 0, então não há um número único.',
            left: '0 vale logo antes de 3 km. Chegando pelo outro lado, você obtém 2, então não há um número único.',
          },
        },
        {
          prompt: 'Seja f(x) = |x − 4|. Qual é a derivada dessa função em x = 4?',
          hint: 'Ache a inclinação um pouco à esquerda desse ponto e um pouco à direita. Elas são iguais?',
          options: {
            mean: 'É 0, o meio do caminho entre −1 e 1',
            right: 'É 1, porque o gráfico sobe a partir dali',
            left: 'É 0, porque esse é o ponto mais baixo',
            none: 'Não existe: −1 à esquerda, 1 à direita',
          },
          repairs: {
            mean: 'Aqui nenhuma reta horizontal se confunde com o gráfico, por mais que você amplie. A média de duas inclinações não é a inclinação da curva.',
            right: '1 vale à direita de 4. Chegando pela esquerda, você obtém −1, então não há um número único.',
            left: 'No fundo de uma curva suave, a inclinação é 0. Aqui o fundo é um bico, e continua sendo um bico com qualquer ampliação.',
          },
        },
        {
          prompt: 'A água entra em uma banheira a 6 litros por minuto. No minuto 5, a torneira é fechada de uma vez. Qual é a derivada do volume exatamente no minuto 5?',
          hint: 'Ache a inclinação um pouco à esquerda desse ponto e um pouco à direita. Elas são iguais?',
          options: {
            mean: 'É 3, o meio do caminho entre 6 e 0',
            right: 'É 0, porque a torneira já está fechada',
            none: 'Não existe: 6 à esquerda, 0 à direita',
            left: 'É 6, porque a água ainda estava correndo',
          },
          repairs: {
            mean: 'Em nenhum momento a água correu a 3 litros por minuto. A média de duas inclinações não é a inclinação da curva.',
            right: '0 vale logo depois do minuto 5. Chegando pelo outro lado, você obtém 6, então não há um número único.',
            left: '6 vale logo antes do minuto 5. Chegando pelo outro lado, você obtém 0, então não há um número único.',
          },
        },
      ],
    },
  },
}

export default text

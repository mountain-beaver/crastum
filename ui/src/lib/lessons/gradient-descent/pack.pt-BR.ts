// Brazilian Portuguese texts of packs/lessons/gradient-descent.json: by task id, version, option key and misconception tag.
import type { PackText } from '../types'

const text: PackText = {
  rev: 1,
  title: 'Descida do gradiente',
  tasks: {
    'one-step': {
      title: 'Um passo para baixo',
      versions: [
        {
          prompt: 'Um botão está na posição w = 2. Ali a inclinação do erro é −3 e o tamanho do passo é 0,1. Onde o botão fica depois de um passo da descida do gradiente?',
          hint: 'A nova posição é a antiga menos o tamanho do passo vezes a inclinação. Atenção ao sinal da inclinação.',
          repairs: {
            uphill: 'Esse é um passo morro acima. A regra subtrai o tamanho do passo vezes a inclinação, então aqui o botão vai para a direita.',
            'whole-slope': 'Aqui a inclinação inteira foi subtraída. Primeiro multiplique a inclinação pelo tamanho do passo, só depois subtraia.',
            'step-only': 'Esse é o comprimento do passo. A pergunta é onde o botão fica, então parta da posição antiga.',
          },
        },
        {
          prompt: 'Um botão está na posição w = 5. Ali a inclinação do erro é 4 e o tamanho do passo é 0,2. Onde o botão fica depois de um passo da descida do gradiente?',
          hint: 'A nova posição é a antiga menos o tamanho do passo vezes a inclinação. Atenção ao sinal da inclinação.',
          repairs: {
            uphill: 'Esse é um passo morro acima. A regra subtrai o tamanho do passo vezes a inclinação, então aqui o botão vai para a esquerda.',
            'whole-slope': 'Aqui a inclinação inteira foi subtraída. Primeiro multiplique a inclinação pelo tamanho do passo, só depois subtraia.',
            'step-only': 'Esse é o comprimento do passo. A pergunta é onde o botão fica, então parta da posição antiga.',
          },
        },
        {
          prompt: 'Um botão está na posição w = −1. Ali a inclinação do erro é −6 e o tamanho do passo é 0,5. Onde o botão fica depois de um passo da descida do gradiente?',
          hint: 'A nova posição é a antiga menos o tamanho do passo vezes a inclinação. Atenção ao sinal da inclinação.',
          repairs: {
            uphill: 'Esse é um passo morro acima. A regra subtrai o tamanho do passo vezes a inclinação, então aqui o botão vai para a direita.',
            'whole-slope': 'Aqui a inclinação inteira foi subtraída. Primeiro multiplique a inclinação pelo tamanho do passo, só depois subtraia.',
            'step-only': 'Esse é o comprimento do passo. A pergunta é onde o botão fica, então parta da posição antiga.',
          },
        },
        {
          prompt: 'Um botão está na posição w = −2. Ali a inclinação do erro é 5 e o tamanho do passo é 0,1. Onde o botão fica depois de um passo da descida do gradiente?',
          hint: 'A nova posição é a antiga menos o tamanho do passo vezes a inclinação. Atenção ao sinal da inclinação.',
          repairs: {
            uphill: 'Esse é um passo morro acima. A regra subtrai o tamanho do passo vezes a inclinação, então aqui o botão vai para a esquerda.',
            'whole-slope': 'Aqui a inclinação inteira foi subtraída. Primeiro multiplique a inclinação pelo tamanho do passo, só depois subtraia.',
            'step-only': 'Esse é o comprimento do passo. A pergunta é onde o botão fica, então parta da posição antiga.',
          },
        },
      ],
    },
    'step-size': {
      title: 'O que faz o tamanho do passo',
      versions: [
        {
          prompt: 'Nesta curva de erro, a inclinação em qualquer ponto é 4w, então o fundo está em w = 0. O botão começa em w = 1 e o tamanho do passo é 0,4. O que ele vai fazer, passo após passo?',
          hint: 'Dê um passo à mão. Depois compare a nova posição com a antiga: de que lado do zero ela está e se chegou mais perto.',
          options: {
            creep: 'Aproxima-se por um lado só, sem nunca cruzar o fundo',
            bounce: 'Pula por cima do fundo a cada vez e ainda assim se aproxima',
            escape: 'Pula por cima do fundo a cada vez e vai ficando mais longe',
            land: 'Cai no fundo em um só passo e fica lá',
          },
          repairs: {
            creeps: 'Um passo dá 1 − 0,4 · 4 = −0,6. O sinal mudou, então o botão já está do outro lado.',
            escapes: 'Ele cruza o fundo, sim, mas olhe a distância: era 1 e virou 0,6. A próxima é 0,36.',
            lands: 'Para chegar de uma vez, o tamanho do passo vezes a inclinação precisa dar exatamente 1. Aqui dá 0,4 · 4 = 1,6, longe demais.',
          },
        },
        {
          prompt: 'Nesta curva de erro, a inclinação em qualquer ponto é 4w, então o fundo está em w = 0. O botão começa em w = 1 e o tamanho do passo é 0,1. O que ele vai fazer, passo após passo?',
          hint: 'Dê um passo à mão. Depois compare a nova posição com a antiga: de que lado do zero ela está e se chegou mais perto.',
          options: {
            creep: 'Aproxima-se por um lado só, sem nunca cruzar o fundo',
            bounce: 'Pula por cima do fundo a cada vez e ainda assim se aproxima',
            escape: 'Pula por cima do fundo a cada vez e vai ficando mais longe',
            land: 'Cai no fundo em um só passo e fica lá',
          },
          repairs: {
            bounces: 'Um passo dá 1 − 0,1 · 4 = 0,6. O sinal é o mesmo, então o fundo não foi cruzado.',
            escapes: 'Um passo dá 1 − 0,1 · 4 = 0,6. Isso é mais perto de zero, e do mesmo lado.',
            lands: 'Para chegar de uma vez, o tamanho do passo vezes a inclinação precisa dar exatamente 1. Aqui dá apenas 0,4.',
          },
        },
        {
          prompt: 'Nesta curva de erro, a inclinação em qualquer ponto é 4w, então o fundo está em w = 0. O botão começa em w = 1 e o tamanho do passo é 0,6. O que ele vai fazer, passo após passo?',
          hint: 'Dê um passo à mão. Depois compare a nova posição com a antiga: de que lado do zero ela está e se chegou mais perto.',
          options: {
            creep: 'Aproxima-se por um lado só, sem nunca cruzar o fundo',
            bounce: 'Pula por cima do fundo a cada vez e ainda assim se aproxima',
            escape: 'Pula por cima do fundo a cada vez e vai ficando mais longe',
            land: 'Cai no fundo em um só passo e fica lá',
          },
          repairs: {
            creeps: 'Um passo dá 1 − 0,6 · 4 = −1,4. O sinal mudou, então o fundo foi cruzado.',
            bounces: 'Ele cruza o fundo, sim, mas a distância era 1 e virou 1,4. A inclinação seguinte é maior, então o próximo salto é mais longo.',
            lands: 'Para chegar de uma vez, o tamanho do passo vezes a inclinação precisa dar exatamente 1. Aqui dá 0,6 · 4 = 2,4, muito além.',
          },
        },
        {
          prompt: 'Nesta curva de erro, a inclinação em qualquer ponto é 4w, então o fundo está em w = 0. O botão começa em w = 1 e o tamanho do passo é 0,25. O que ele vai fazer, passo após passo?',
          hint: 'Dê um passo à mão. Depois compare a nova posição com a antiga: de que lado do zero ela está e se chegou mais perto.',
          options: {
            creep: 'Aproxima-se por um lado só, sem nunca cruzar o fundo',
            bounce: 'Pula por cima do fundo a cada vez e ainda assim se aproxima',
            escape: 'Pula por cima do fundo a cada vez e vai ficando mais longe',
            land: 'Cai no fundo em um só passo e fica lá',
          },
          repairs: {
            creeps: 'Um passo dá 1 − 0,25 · 4 = 0. Não sobra caminho para se arrastar.',
            bounces: 'Um passo dá 1 − 0,25 · 4 = 0. O botão para no fundo e não passa para o outro lado.',
            escapes: 'Um passo dá 1 − 0,25 · 4 = 0. No fundo a inclinação é 0, então o passo seguinte também é 0.',
          },
        },
      ],
    },
    'one-jump': {
      title: 'Até o fundo em um só passo',
      versions: [
        {
          prompt: 'Outra curva de erro: a inclinação em qualquer ponto é 5w. O botão está em w = 3. Que tamanho de passo leva o botão ao fundo, w = 0, em exatamente um passo?',
          hint: 'O passo precisa cobrir toda a distância até o fundo. Calcule a inclinação no ponto onde o botão está e veja por quanto ela precisa ser multiplicada.',
          repairs: {
            'copied-model': 'O valor 0,5 servia para a curva do modelo, em que a inclinação é 2w. Aqui a curva é mais íngreme: a inclinação neste ponto é 15.',
            'slope-factor': 'A inclinação aqui não é 5, e sim 5 · 3 = 15. O tamanho do passo vezes 15 precisa dar 3.',
          },
        },
        {
          prompt: 'Outra curva de erro: a inclinação em qualquer ponto é 4w. O botão está em w = 6. Que tamanho de passo leva o botão ao fundo, w = 0, em exatamente um passo?',
          hint: 'O passo precisa cobrir toda a distância até o fundo. Calcule a inclinação no ponto onde o botão está e veja por quanto ela precisa ser multiplicada.',
          repairs: {
            'copied-model': 'O valor 0,5 servia para a curva do modelo, em que a inclinação é 2w. Aqui a curva é mais íngreme: a inclinação neste ponto é 24.',
            'slope-factor': 'A inclinação aqui não é 4, e sim 4 · 6 = 24. O tamanho do passo vezes 24 precisa dar 6.',
          },
        },
        {
          prompt: 'Outra curva de erro: a inclinação em qualquer ponto é 10w. O botão está em w = 2. Que tamanho de passo leva o botão ao fundo, w = 0, em exatamente um passo?',
          hint: 'O passo precisa cobrir toda a distância até o fundo. Calcule a inclinação no ponto onde o botão está e veja por quanto ela precisa ser multiplicada.',
          repairs: {
            'copied-model': 'O valor 0,5 servia para a curva do modelo, em que a inclinação é 2w. Aqui a curva é mais íngreme: a inclinação neste ponto é 20.',
            'slope-factor': 'A inclinação aqui não é 10, e sim 10 · 2 = 20. O tamanho do passo vezes 20 precisa dar 2.',
          },
        },
        {
          prompt: 'Outra curva de erro: a inclinação em qualquer ponto é 8w. O botão está em w = 2. Que tamanho de passo leva o botão ao fundo, w = 0, em exatamente um passo?',
          hint: 'O passo precisa cobrir toda a distância até o fundo. Calcule a inclinação no ponto onde o botão está e veja por quanto ela precisa ser multiplicada.',
          repairs: {
            'copied-model': 'O valor 0,5 servia para a curva do modelo, em que a inclinação é 2w. Aqui a curva é mais íngreme: a inclinação neste ponto é 16.',
            'slope-factor': 'A inclinação aqui não é 8, e sim 8 · 2 = 16. O tamanho do passo vezes 16 precisa dar 2.',
          },
        },
      ],
    },
    'two-knobs': {
      title: 'Encontre o erro',
      versions: [
        {
          prompt: 'Um passo com dois botões. Agora, a = 4 e b = 1. A inclinação ao longo de a é 2, ao longo de b é −6, e o tamanho do passo é 0,5. Qual é a primeira linha errada desta resolução?\n1. Passo de a: 0,5 · 2 = 1\n2. Novo a: 4 − 1 = 3\n3. Passo de b: 0,5 · (−6) = −3\n4. Novo b: 1 − 3 = −2',
          hint: 'Confira cada linha com a regra: cada botão tem a própria inclinação, e o passo é subtraído.',
          options: {
            '1': 'Linha 1',
            '2': 'Linha 2',
            '3': 'Linha 3',
            '4': 'Linha 4',
          },
          repairs: {
            'line-1': 'A linha 1 está certa: tamanho do passo 0,5 vezes a inclinação ao longo de a, que é 2.',
            'line-2': 'A linha 2 está certa: o passo é subtraído, 4 − 1 = 3.',
            'line-3': 'A linha 3 está certa: a inclinação ao longo de b é negativa, então o passo é −3 mesmo. Agora veja o que se faz com ele.',
          },
        },
        {
          prompt: 'Um passo com dois botões. Agora, a = 3 e b = 2. A inclinação ao longo de a é 4, ao longo de b é −2, e o tamanho do passo é 0,5. Qual é a primeira linha errada desta resolução?\n1. Passo de a: 0,5 · 4 = 2\n2. Novo a: 3 − 2 = 1\n3. Passo de b: 0,5 · 4 = 2\n4. Novo b: 2 − 2 = 0',
          hint: 'Confira cada linha com a regra: cada botão tem a própria inclinação, e o passo é subtraído.',
          options: {
            '1': 'Linha 1',
            '2': 'Linha 2',
            '3': 'Linha 3',
            '4': 'Linha 4',
          },
          repairs: {
            'line-1': 'A linha 1 está certa: tamanho do passo 0,5 vezes a inclinação ao longo de a, que é 4.',
            'line-2': 'A linha 2 está certa: o passo é subtraído, 3 − 2 = 1.',
            'line-4': 'A linha 4 só repete um erro anterior: o passo que ela subtrai já estava errado. Que inclinação entrou nele?',
          },
        },
        {
          prompt: 'Um passo com dois botões. Agora, a = 6 e b = 5. A inclinação ao longo de a é 2, ao longo de b é 4, e o tamanho do passo é 0,5. Qual é a primeira linha errada desta resolução?\n1. Passo de a: 0,5 · 2 = 1\n2. Novo a: 6 + 1 = 7\n3. Passo de b: 0,5 · 4 = 2\n4. Novo b: 5 − 2 = 3',
          hint: 'Confira cada linha com a regra: cada botão tem a própria inclinação, e o passo é subtraído.',
          options: {
            '1': 'Linha 1',
            '2': 'Linha 2',
            '3': 'Linha 3',
            '4': 'Linha 4',
          },
          repairs: {
            'line-1': 'A linha 1 está certa: tamanho do passo 0,5 vezes a inclinação ao longo de a, que é 2.',
            'line-3': 'A linha 3 está certa: b tem a própria inclinação, 4, e 0,5 · 4 = 2.',
            'line-4': 'A linha 4 está certa: o passo é subtraído, 5 − 2 = 3.',
          },
        },
        {
          prompt: 'Um passo com dois botões. Agora, a = 5 e b = 3. A inclinação ao longo de a é 6, ao longo de b é 2, e o tamanho do passo é 0,5. Qual é a primeira linha errada desta resolução?\n1. Passo de a: 6 − 0,5 = 5,5\n2. Novo a: 5 − 5,5 = −0,5\n3. Passo de b: 0,5 · 2 = 1\n4. Novo b: 3 − 1 = 2',
          hint: 'Confira cada linha com a regra: cada botão tem a própria inclinação, e o passo é subtraído.',
          options: {
            '1': 'Linha 1',
            '2': 'Linha 2',
            '3': 'Linha 3',
            '4': 'Linha 4',
          },
          repairs: {
            'line-2': 'A linha 2 subtrai o passo, como deve. O próprio passo é que já estava errado antes disso.',
            'line-3': 'A linha 3 está certa: tamanho do passo 0,5 vezes a inclinação ao longo de b, que é 2.',
            'line-4': 'A linha 4 está certa: o passo é subtraído, 3 − 1 = 2.',
          },
        },
      ],
    },
    stuck: {
      title: 'Por que parou',
      versions: [
        {
          prompt: 'O mesmo modelo foi treinado duas vezes, a partir de lugares diferentes. O treino A parou com erro 0,9, e o treino B, com 0,2. Nos dois, a inclinação agora é 0. Por que mais mil passos não vão ajudar o treino A?',
          hint: 'Veja do que é feito um passo quando a inclinação é zero.',
          options: {
            small: 'O tamanho do passo era pequeno demais para chegar lá',
            best: '0,9 é o menor erro que este modelo consegue ter',
            zero: 'Todo passo é o tamanho do passo vezes 0',
            worn: 'O tamanho do passo se gasta depois de muitos passos',
          },
          repairs: {
            small: 'Um passo pequeno alonga o caminho, mas a inclinação ainda não seria 0. Aqui o treino A já chegou, só que em outro vale.',
            best: 'O treino B é do mesmo modelo e chegou a 0,2. Então existe um lugar mais baixo; o treino A apenas não o enxerga.',
            worn: 'Nesta regra, o tamanho do passo é um número que você escolhe e que não se gasta. Foi o outro fator que virou zero.',
          },
        },
        {
          prompt: 'Um treino parou com erro 1,4, e a inclinação ali é 0. Você sabe que este modelo consegue chegar a 0,3. O que pode mudar o resultado?',
          hint: 'Pergunte sobre cada opção: ela dá ao botão um passo diferente de zero?',
          options: {
            more: 'Muitos outros passos a partir de onde o botão está',
            restart: 'Começar de novo a partir de outro lugar',
            tiny: 'Um passo menor a partir de onde o botão está',
            nothing: 'Nada: inclinação 0 significa o menor erro',
          },
          repairs: {
            more: 'Cada um desses passos é o tamanho do passo vezes 0. Mil zeros continuam sendo zero.',
            tiny: 'Um passo menor vezes uma inclinação 0 continua sendo 0. O botão não se move.',
            nothing: 'Inclinação 0 diz que o chão é plano aqui. Não diz nada sobre lugares mais distantes.',
          },
        },
        {
          prompt: 'O botão começa exatamente no topo arredondado de um morro entre dois vales. O vale da esquerda é mais fundo. O que faz a descida do gradiente?',
          hint: 'A regra só olha a inclinação sob o botão. Quanto ela vale bem no topo?',
          options: {
            deep: 'Vai para a esquerda, para o vale mais fundo',
            near: 'Vai para o vale mais próximo',
            random: 'Escolhe um lado ao acaso',
            stays: 'Fica no topo',
          },
          repairs: {
            deep: 'A regra não sabe que existe um vale mais fundo. Ela sabe a inclinação aqui, e aqui ela é 0.',
            near: 'Para escolher o vale mais próximo, seria preciso ver os dois. A regra só conhece a inclinação aqui, que é 0.',
            random: 'Não há nada de aleatório na regra: posição antiga menos tamanho do passo vezes inclinação. Com inclinação 0, a posição continua a mesma.',
          },
        },
      ],
    },
    plateau: {
      title: 'Um longo platô',
      versions: [
        {
          prompt: 'Em um platô amplo, a inclinação é 0,002 em toda parte, e o tamanho do passo é 0,5. A borda do platô está a 3 de distância, ladeira abaixo. De quantos passos a descida do gradiente precisa para chegar lá?',
          hint: 'Primeiro descubra quanto um passo move o botão. Depois veja quantos passos desses cabem na distância.',
          repairs: {
            'slope-forgotten': 'Isso valeria se cada passo tivesse 0,5 de comprimento. O passo ainda é multiplicado pela inclinação, que é minúscula aqui.',
            'size-forgotten': 'Isso valeria se cada passo tivesse 0,002 de comprimento. A inclinação ainda é multiplicada pelo tamanho do passo: um passo é 0,001.',
          },
        },
        {
          prompt: 'Em um platô amplo, a inclinação é 0,001 em toda parte, e o tamanho do passo é 0,1. A borda do platô está a 5 de distância, ladeira abaixo. De quantos passos a descida do gradiente precisa para chegar lá?',
          hint: 'Primeiro descubra quanto um passo move o botão. Depois veja quantos passos desses cabem na distância.',
          repairs: {
            'slope-forgotten': 'Isso valeria se cada passo tivesse 0,1 de comprimento. O passo ainda é multiplicado pela inclinação, que é minúscula aqui.',
            'size-forgotten': 'Isso valeria se cada passo tivesse 0,001 de comprimento. A inclinação ainda é multiplicada pelo tamanho do passo: um passo é 0,0001.',
          },
        },
        {
          prompt: 'Em um platô amplo, a inclinação é 0,01 em toda parte, e o tamanho do passo é 0,2. A borda do platô está a 4 de distância, ladeira abaixo. De quantos passos a descida do gradiente precisa para chegar lá?',
          hint: 'Primeiro descubra quanto um passo move o botão. Depois veja quantos passos desses cabem na distância.',
          repairs: {
            'slope-forgotten': 'Isso valeria se cada passo tivesse 0,2 de comprimento. O passo ainda é multiplicado pela inclinação, que é minúscula aqui.',
            'size-forgotten': 'Isso valeria se cada passo tivesse 0,01 de comprimento. A inclinação ainda é multiplicada pelo tamanho do passo: um passo é 0,002.',
          },
        },
        {
          prompt: 'Em um platô amplo, a inclinação é 0,004 em toda parte, e o tamanho do passo é 0,5. A borda do platô está a 1 de distância, ladeira abaixo. De quantos passos a descida do gradiente precisa para chegar lá?',
          hint: 'Primeiro descubra quanto um passo move o botão. Depois veja quantos passos desses cabem na distância.',
          repairs: {
            'slope-forgotten': 'Isso valeria se cada passo tivesse 0,5 de comprimento. O passo ainda é multiplicado pela inclinação, que é minúscula aqui.',
            'size-forgotten': 'Isso valeria se cada passo tivesse 0,004 de comprimento. A inclinação ainda é multiplicada pelo tamanho do passo: um passo é 0,002.',
          },
        },
      ],
    },
  },
}

export default text

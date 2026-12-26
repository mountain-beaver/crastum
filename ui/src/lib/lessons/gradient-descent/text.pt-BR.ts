import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import type { Words } from './words'
import { ptBR } from './words.pt-BR'

const text: LessonText<Section, Reply, Words> = {
  lead: 'Como uma máquina encontra o fundo sem enxergá-lo.',
  predict: {
    title: 'No meio da neblina',
    text: 'Você está em uma encosta, no meio de uma neblina densa. Sente o chão sob os pés e não enxerga nada além de alguns passos. Seu objetivo é chegar ao lugar mais baixo de toda a região. À sua direita, o terreno desce.\n\nOnde fica esse lugar mais baixo?',
    options: { left: 'À esquerda', right: 'À direita', unknown: 'Daqui não dá para saber' },
    replies: {
      right: 'A neblina se foi. Há um vale à direita, mas o mais fundo estava à esquerda, atrás do morro. A inclinação sob os seus pés foi honesta sobre o próximo passo. Sobre a região inteira, ela não disse nada.',
      left: 'Fica mesmo à esquerda, atrás do morro. Mas não foi o chão que contou isso: ele puxava você para a direita. A inclinação sob os pés é honesta sobre o próximo passo e não diz nada sobre a região inteira.',
      unknown: 'Ninguém saberia. A inclinação sob os pés é honesta sobre o próximo passo e não diz nada sobre a região inteira. Descendo pela direita, você nunca teria encontrado o vale mais fundo.',
    },
  },
  sections: {
    rule: {
      title: 'Um passo contra a inclinação',
      text: String.raw`É assim que quase toda rede neural aprende. Imagine um modelo com um único [[1:botão]] de girar, $\hl{1}{w}$. A bolinha mostra a posição do botão, e a altura mostra o **erro**, também chamado de perda: quão mal o modelo faz o seu trabalho. Queremos descer.

A máquina não vê a curva. Conhece apenas a [[2:inclinação]] no ponto onde está. Inclinação positiva: a curva sobe para a direita, então vá para a esquerda. Negativa: vá para a direita. Por isso a inclinação é subtraída:

$$\hl{1}{w} \leftarrow \hl{1}{w} - \hl{3}{\eta} \cdot \hl{2}{L'(w)}$$

O [[3:tamanho do passo]] $\hl{3}{\eta}$ (lê-se “eta”) é você quem escolhe.`,
      goal: {
        ask: 'Coloque a bolinha em um dos lados e dê passos até ela se acomodar no fundo.',
        done: 'A regra não mudou em nenhum momento, e mesmo assim os passos foram encurtando sozinhos. Perto do fundo, a inclinação é quase zero, e o passo também.',
      },
    },
    size: {
      title: 'Pequeno demais, grande demais',
      text: String.raw`A regra continua a mesma, e o [[3:tamanho do passo]] decide tudo. Se for minúsculo, a bolinha se arrasta e você paga com tempo. Maior, ela chega em poucos passos. Maior ainda, ela passa voando por cima do fundo e cai do outro lado.

Eis a armadilha. Se aquele lado for mais íngreme, a [[2:inclinação]] ali é maior, o salto seguinte é mais longo, e a cada passo a bolinha sobe mais. A regra não quebrou. Acontece que a inclinação em um ponto não sabe nada sobre o terreno a um [[3:passo]] inteiro dali.`,
      goal: {
        ask: 'Encontre um tamanho de passo que jogue a bolinha para fora do vale.',
        done: 'Isso se chama divergência. Nesta curva, o limite é exatamente 1: com esse tamanho, a bolinha pula de um lado para o outro para sempre, na mesma altura.',
      },
    },
    map: {
      title: 'Dois botões',
      text: String.raw`Com dois botões, a curva vira um relevo. Você o vê de cima: cada anel liga lugares com o mesmo erro, e o fundo fica no meio.

Agora há duas inclinações, uma ao longo de $a$ e outra ao longo de $b$. Juntas, elas formam o [[2:gradiente]], uma seta que aponta para onde o terreno sobe mais depressa. O [[1:ponto]] vai no sentido oposto, cruzando os anéis. Cada botão segue a mesma regra, com a sua própria inclinação:

$$\hl{1}{a} \leftarrow \hl{1}{a} - \hl{3}{\eta}\,\hl{2}{L'_a} \qquad \hl{1}{b} \leftarrow \hl{1}{b} - \hl{3}{\eta}\,\hl{2}{L'_b}$$`,
      goal: {
        ask: 'Encontre um ponto de partida de onde o caminho siga reto, sem zigue-zague.',
        done: 'No eixo do vale alongado, uma das duas inclinações é zero. De quase qualquer outro lugar, a descida mais íngreme não aponta para o fundo, e o ponto fica quicando entre as paredes.',
      },
    },
    valleys: {
      title: 'Um fundo, mas o errado',
      text: String.raw`Voltemos ao lugar do começo, agora sem neblina. Este relevo tem dois fundos, e nos dois a [[2:inclinação]] é zero. Um [[3:passo]] é o tamanho do passo vezes a inclinação, então ali ele também é zero. A bolinha para de vez e nunca fica sabendo que há um lugar mais baixo atrás do morro.

O ponto de partida decide onde ela termina. Por isso, costuma-se treinar um modelo várias vezes, a partir de lugares diferentes, e dar passos maiores no início: eles levam a bolinha por cima de buracos pequenos.`,
      goal: {
        ask: 'Solte a bolinha de modo que ela termine no vale mais fundo.',
        done: 'A fronteira passa pelo alto do morro. Desloque a partida um fio de cabelo para o outro lado dela, e o final será outro.',
      },
    },
  },
  limits: 'Um modelo de verdade tem milhões ou bilhões de botões, e nenhum desenho consegue mostrar isso. Ali, buracos fechados são mais raros; o que mais atrapalha são longos trechos quase planos e pontos de sela. Além disso, a inclinação é medida em um punhado de exemplos sorteados, e não em todos, por isso o caminho real treme.',
  uses: 'Um modelo de linguagem tenta adivinhar a próxima palavra, erra, e cada um dos seus bilhões de botões se move um pouco contra a própria inclinação. Depois vem o próximo trecho de texto.',
  keep: 'Cada botão se move contra a própria inclinação, e quanto mais íngreme ela é, mais longo é o movimento.',
  next: { title: 'O neurônio', why: 'O que são esses botões e por que um modelo precisa de tantos.' },
  words: ptBR,
}

export default text

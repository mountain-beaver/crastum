import type { LessonText } from '../types'
import type { Reply, Section } from './model.svelte'
import type { Words } from './words'
import { ptBR } from './words.pt-BR'

const text: LessonText<Section, Reply, Words> = {
  lead: 'Qual é a velocidade em um único instante?',
  predict: {
    title: 'O que o velocímetro marca',
    text: String.raw`Um trem sai da estação. Em $t$ segundos, ele percorre $t^2$ metros. O que o velocímetro marca exatamente no segundo 2?

Em um único instante, o trem percorre zero metro em zero segundo, e não há o que dividir. Mesmo assim, o ponteiro está apontando para algum número.

Gire a reta até ela seguir na mesma direção da curva nesse ponto. A inclinação dela será o seu palpite.`,
    commit: 'Este é o meu palpite',
    replies: {
      close: 'Sua reta: {value} m/s. O velocímetro marca 4. O olho chega surpreendentemente perto desse número. Agora vamos aprender a calculá-lo.',
      steep: 'Sua reta: {value} m/s. O velocímetro marca 4. Veja como a reta está agora: ela acompanha a curva nesse ponto, enquanto a sua atravessava a curva e subia demais. Agora vamos aprender a calcular esse número.',
      flat: 'Sua reta: {value} m/s. O velocímetro marca 4. Veja como a reta está agora: ela acompanha a curva nesse ponto, enquanto a sua atravessava a curva e ficava para trás. Agora vamos aprender a calcular esse número.',
    },
  },
  sections: {
    secant: {
      title: 'Dois pontos em vez de um',
      text: String.raw`Um ponto só não basta para medir uma velocidade, então pegue dois: o segundo 2 e um instante [[1:$h$ segundos depois]]. Nesse intervalo, o trem percorre [[2:mais alguns metros]]. Chame de $f(t) = t^2$ os metros após $t$ segundos. Dividindo os metros pelo tempo, você tem a velocidade média. No gráfico, ela é a [[3:inclinação]] da secante, a reta que passa pelos dois pontos:

$$\hl{3}{\text{inclinação}} = \frac{\hl{2}{f(2+h)-f(2)}}{\hl{1}{h}}$$

A média não é fiel ao que acontece no segundo 2, porque o trem continua acelerando. Mas, quanto mais perto está o segundo ponto, menos tempo há para acelerar.`,
      goal: {
        ask: 'Aproxime o segundo ponto até a inclinação ficar abaixo de 4,1.',
        done: 'A inclinação está chegando perto de 4. Mas os pontos não podem se juntar: por um ponto só passa qualquer reta que você quiser.',
      },
    },
    zoom: {
      title: 'Para onde o valor caminha',
      text: String.raw`Agora com letras. Enquanto [[1:$h$]] não é zero, você pode dividir por ele, e ele se cancela:

$$\frac{(2+h)^2-4}{\hl{1}{h}} = \frac{4h+h^2}{\hl{1}{h}} = 4+\hl{1}{h}$$

Quanto menor é [[1:$h$]], mais perto de 4 fica a [[3:inclinação]], tão perto quanto você quiser. Esse número se chama **derivada** e se escreve $\hl{3}{f'(2)} = 4$.

O gráfico diz a mesma coisa. Olhe o ponto com uma lupa: a curva vai se endireitando até se confundir com uma única reta, a [[3:tangente]].`,
      goal: {
        ask: 'Amplie até não conseguir mais distinguir a curva da reta.',
        done: 'É por isso que a derivada é tão útil: em um trecho pequeno, você pode trocar qualquer curva suave por uma reta, e com retas é fácil fazer contas.',
      },
    },
    trace: {
      title: 'Uma inclinação em cada ponto',
      text: String.raw`Até aqui, o ponto estava parado. Agora leve o ponto pela curva e observe a metade de baixo: ali se desenha a [[3:inclinação]] em cada lugar, e não a altura. O resultado é uma nova curva, $\hl{3}{f'(x)}$.

A leitura é assim. Onde a curva de cima sobe, a de baixo está acima de zero. Onde ela desce, abaixo de zero. No alto de um morro e no fundo de um vale, a [[3:tangente]] fica horizontal, e $\hl{3}{f'(x)}$ é zero. A altura não importa: um planalto lá no alto continua sendo plano.`,
      goal: {
        ask: 'Leve o ponto até um lugar onde a inclinação seja zero.',
        done: 'Aqui a curva muda de rumo. É assim que se encontram os lugares mais altos e mais baixos sem testar um por um.',
      },
    },
    corner: {
      title: 'Onde não há tangente',
      text: String.raw`A lupa nem sempre ajuda. Pegue um gráfico com um bico, $f(x) = |x|$. Com o segundo ponto à direita, a [[3:inclinação]] é 1; à esquerda, é −1. Por mais que você amplie, o bico continua sendo um bico. Não existe um número único, portanto nesse ponto não há derivada.

Uma curva pode ser suave em quase toda parte e ainda ter um lugar assim: uma bola que bate no chão, um preço que salta para outra tarifa.`,
      goal: {
        ask: 'Passe o segundo ponto para o outro lado do bico e compare as inclinações.',
        done: 'Bem no meio entre −1 e 1 fica o 0, mas ele também não serve: nenhuma reta horizontal se confunde com esse bico, por mais que se amplie.',
      },
    },
  },
  limits: 'Medições reais chegam aos saltos, digamos uma vez por segundo, e não dá para usar um h menor que isso. E, se h for minúsculo, o erro da medição fica maior que a própria distância percorrida. Na prática, escolhe-se um h pequeno, mas não o menor possível.',
  uses: 'O velocímetro de um carro faz o que você fez com o segundo ponto: conta quanto a roda girou em um curto intervalo de tempo e divide.',
  keep: 'A derivada é a inclinação de uma curva em um ponto: o número para o qual tende a inclinação da reta por dois pontos quando eles se aproximam.',
  next: { title: 'A regra da cadeia', why: 'Qual é a inclinação quando uma grandeza move outra, e essa move uma terceira?' },
  words: ptBR,
}

export default text

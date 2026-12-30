/** Guia de montagem: conhecimento geral, sem preço nem peça do catálogo. O manual da placa-mãe manda. */
import type { SearchPage } from './render.ts'

interface Step {
  title: string
  items: string[]
}

const STEPS: Step[] = [
  {
    title: 'Antes de abrir as caixas',
    items: [
      'Separe uma chave Phillips média e uma mesa livre. A caixa de papelão da placa-mãe serve de apoio.',
      'Toque em uma parte de metal sem pintura antes de pegar cada peça, para descarregar a eletricidade do corpo. Segure as placas pelas bordas.',
      'Deixe a fonte fora da tomada até o último passo.',
      'Tenha o manual da placa-mãe por perto. Se ele disser algo diferente deste guia, siga o manual.',
    ],
  },
  {
    title: 'Processador',
    items: [
      'Levante a alavanca do soquete. Alinhe o triângulo do canto do processador com o triângulo do soquete.',
      'Solte o processador no lugar, sem apertar. Se ele não assentar sozinho, está virado.',
      'Baixe a alavanca. Nos Intel, e nos AMD com soquete AM5, os pinos ficam na placa-mãe: não encoste neles.',
    ],
  },
  {
    title: 'Memória',
    items: [
      'Abra as travas do encaixe. O pente só entra de um lado: confira o corte no meio.',
      'Aperte as duas pontas até a trava fechar com um clique.',
      'Com um pente só, use o encaixe que o manual indica. Costuma ser o segundo a partir do processador.',
    ],
  },
  {
    title: 'SSD',
    items: [
      'O SSD M.2, em formato de palito, entra inclinado no encaixe da placa-mãe. Depois deite e prenda com o parafuso que vem com a placa.',
      'O SSD de 2,5 polegadas é parafusado no gabinete e usa dois cabos: um de dados, até a placa-mãe, e um de energia, que sai da fonte.',
    ],
  },
  {
    title: 'Cooler',
    items: [
      'Tire o plástico da base, se houver. O cooler que vem na caixa do processador já costuma ter pasta térmica. Se a base estiver limpa, ponha uma gota do tamanho de um grão de arroz no centro do processador.',
      'Aperte os parafusos aos poucos, em cruz, para o peso ficar igual dos quatro lados.',
      'Ligue o cabo da ventoinha no conector CPU_FAN da placa-mãe. Sem ele, o processador esquenta e o PC desliga.',
    ],
  },
  {
    title: 'Placa-mãe e fonte no gabinete',
    items: [
      'Encaixe por dentro a chapinha de metal das entradas traseiras, se a placa-mãe trouxer uma solta.',
      'Confira se há um pino de apoio embaixo de cada furo da placa-mãe, e nenhum sobrando. Um apoio fora do lugar pode causar curto.',
      'Parafuse a placa-mãe sem forçar e prenda a fonte.',
      'Se a fonte tiver uma chave de 115 V e 230 V, ponha na tensão da sua tomada. No lugar errado, ela pode queimar ou não ligar. Na dúvida, pergunte a um eletricista.',
      'Nunca abra a fonte, nem desligada: ela guarda carga perigosa.',
    ],
  },
  {
    title: 'Cabos',
    items: [
      'O maior, de 24 pinos, alimenta a placa-mãe.',
      'O de 4 ou 8 pinos marcado como CPU vai perto do processador. Esquecer este cabo é um motivo comum de o PC não ligar.',
      'Os fios finos do gabinete (botão de ligar, luzes, USB e som) vão nos pinos que o manual mostra.',
      'Ligue as ventoinhas do gabinete na placa-mãe ou na fonte.',
    ],
  },
  {
    title: 'Placa de vídeo, se houver',
    items: [
      'Tire as chapinhas traseiras do gabinete na altura do encaixe mais longo, o mais perto do processador.',
      'Encaixe a placa até a trava fechar e prenda com parafuso.',
      'Se ela tiver conector de energia, use o cabo marcado como PCIe. O cabo de CPU é parecido, mas não é o mesmo.',
    ],
  },
  {
    title: 'Primeira vez ligado',
    items: [
      'Ligue o monitor na placa de vídeo. Só use a saída da placa-mãe se o PC não tiver placa de vídeo.',
      'Ligue a fonte na tomada, vire a chave dela e aperte o botão do gabinete.',
      'Aperte Delete ou F2 assim que ligar para entrar na BIOS. Confira se aparecem o processador, toda a memória e o SSD.',
      'Se a memória aparecer mais lenta do que o anunciado, procure a opção XMP, DOCP ou EXPO.',
    ],
  },
  {
    title: 'Sistema',
    items: [
      'Em outro computador, prepare um pendrive de 8 GB ou mais com a ferramenta da Microsoft ou com a distribuição Linux que preferir. Tudo o que estiver no pendrive é apagado.',
      'Ligue o PC com o pendrive e siga a instalação.',
      'No fim, instale o programa de vídeo pelo site da AMD, da Intel ou da NVIDIA.',
    ],
  },
]

const FIRST_WEEK = [
  'Grave um vídeo abrindo cada caixa, com a etiqueta aparecendo.',
  'Confira se o modelo escrito na peça é o do anúncio, e não só o da caixa.',
  'Monte e ligue o PC logo, mesmo sem ter tudo. Peça parada na caixa perde o prazo.',
  'Veja na BIOS se aparecem o processador certo e toda a memória.',
  'Deixe o PC ligado algumas horas com um jogo ou um vídeo. Se travar ou desligar, anote o que estava aberto.',
  'Algo errado? Peça a devolução pelo site da loja, dentro do prazo, e guarde as mensagens.',
]

const TROUBLE: [string, string][] = [
  ['Nada acende', 'Confira a chave atrás da fonte, o cabo de 24 pinos e os fios do botão de ligar.'],
  ['Acende, mas não dá imagem', 'Veja se o monitor está na placa de vídeo, se o cabo de CPU está ligado e se a memória fechou com clique. Teste com um pente só.'],
  ['Continua sem imagem', 'A placa-mãe pode ter uma BIOS antiga, que não conhece o processador. A loja ou uma assistência consegue atualizar.'],
  ['Liga e desliga sozinho', 'Confira o cooler: ele pode estar solto, com o plástico na base ou com a ventoinha desligada.'],
]

const DESCRIPTION = 'O passo a passo para montar o PC em casa: processador, memória, SSD, cooler, cabos, primeira vez ligado e o que conferir se não der imagem.'

export const assemblyPage: SearchPage = {
  slug: 'como-montar-pc',
  group: 'Depois da compra',
  label: 'Como montar o PC',
  title: 'Como montar um PC, passo a passo',
  heading: 'Como montar um PC, passo a passo',
  description: DESCRIPTION,
  updatedAt: '2026-12-30T12:00:00Z',
  parts: [],
  body: () => `
      <p>As peças chegaram? Siga a ordem abaixo. Reserve uma tarde se for a primeira vez, e confira se veio tudo certo antes de começar.</p>
      <section aria-labelledby="sete-dias">
      <h2 id="sete-dias">Nos primeiros 7 dias</h2>
      <p>Comprou pela internet? Você tem 7 dias depois de receber para desistir e devolver, pelo Código de Defesa do Consumidor (art. 49). Use esse prazo para testar tudo:</p>
      <ul>${FIRST_WEEK.map((item) => `
        <li>${item}</li>`).join('')}
      </ul>
      </section>${STEPS.map((step, index) => `
      <h2>${index + 1}. ${step.title}</h2>
      <ul>${step.items.map((item) => `
        <li>${item}</li>`).join('')}
      </ul>`).join('')}
      <h2>Se não ligar</h2>
      <p>Tire o cabo da tomada antes de mexer em qualquer peça.</p>
      <ul>${TROUBLE.map(([problem, fix]) => `
        <li><strong>${problem}:</strong> ${fix}</li>`).join('')}
      </ul>
      <p><a class="cta" href="/montar/orcamento">Ainda não tem as peças? Monte a lista</a></p>`,
}

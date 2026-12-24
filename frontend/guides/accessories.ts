/** O que comprar além das peças: conhecimento geral, sem preço. Os botões abrem a busca nas lojas afiliadas. */
import { searchNote, searchStores } from '../src/lib/storeSearch.ts'
import { ACCESSORIES_PAGE } from '../src/lib/extras.ts'
import { escapeHtml, type SearchPage } from './render.ts'

interface Accessory {
  title: string
  /** Quando dá para não comprar, ou comprar depois. */
  skip: string
  checks: string[]
  searches: [label: string, query: string][]
}

export const ACCESSORY_LIST: Accessory[] = [
  {
    title: 'Monitor',
    skip: 'Dá para começar com a TV, se ela tiver HDMI. Procure o modo jogo no menu dela, que diminui o atraso da imagem.',
    checks: [
      'Full HD (1920 × 1080) combina com a maioria dos PCs de até uns R$ 4.000. Telas de resolução maior pedem placa de vídeo mais forte.',
      'Mais Hz deixa o movimento mais liso, mas só se o PC fizer tantos quadros. Sem placa de vídeo, 60 a 75 Hz bastam. Com placa, veja antes <a href="/fps-por-placa-de-video">quantos FPS ela faz</a>.',
      'Compare as entradas: a do monitor precisa existir na placa de vídeo. HDMI resolve quase sempre. Alguns monitores só chegam aos Hz do anúncio pelo DisplayPort: a ficha dele diz.',
      'Tela IPS ou VA costuma mostrar cores melhores que a TN, principalmente olhando de lado.',
      'Veja se o cabo vem na caixa e se o monitor tem caixa de som. Muitos não têm.',
    ],
    searches: [['Monitor Full HD', 'Monitor Full HD'], ['Monitor 144 Hz ou mais', 'Monitor gamer Full HD 144Hz']],
  },
  {
    title: 'Teclado e mouse',
    skip: 'Qualquer par USB que você já tenha serve para começar. Troque depois.',
    checks: [
      'Procure teclado ABNT2, com a tecla Ç. O padrão americano (ANSI) funciona, mas a acentuação muda de lugar.',
      'Com fio custa menos e não usa pilha. No sem fio, confira se o receptor USB vem junto.',
      'Teclado de membrana é mais barato e silencioso. O mecânico costuma durar mais e fazer mais barulho.',
      'No mouse, o formato na sua mão importa mais que o número de DPI do anúncio.',
    ],
    searches: [['Kit teclado e mouse', 'Kit teclado ABNT2 e mouse USB'], ['Teclado mecânico', 'Teclado mecânico ABNT2']],
  },
  {
    title: 'Fone ou caixa de som',
    skip: 'O fone do celular funciona no PC, se o plugue for o redondo.',
    checks: [
      'O PC costuma ter uma entrada para som e outra para microfone. Headset com um plugue só pode precisar de um adaptador para o microfone funcionar.',
      'Headset USB não precisa de adaptador e ocupa uma porta.',
      'Para jogar com os amigos, confira se o fone tem microfone. Nem todo fone gamer tem.',
    ],
    searches: [['Headset com microfone', 'Headset com microfone para PC'], ['Caixa de som', 'Caixa de som USB para PC']],
  },
  {
    title: 'Internet',
    skip: 'Se o roteador estiver perto, um cabo de rede é mais barato e mais estável que o Wi-Fi.',
    checks: [
      'Veja na ficha da placa-mãe se ela tem Wi-Fi. A maioria das baratas não tem.',
      'O adaptador USB é o mais simples: basta plugar. Prefira o de duas bandas (2,4 e 5 GHz). A de 5 GHz é mais rápida perto do roteador, e a de 2,4 GHz atravessa melhor as paredes.',
      'Adaptador com antena externa costuma pegar melhor que o do tamanho de uma unha.',
      'Se for instalar o Windows sem cabo, deixe o programa do adaptador em um pendrive: ele pode não funcionar de primeira.',
    ],
    searches: [['Adaptador Wi-Fi', 'Adaptador Wi-Fi USB dual band'], ['Cabo de rede', 'Cabo de rede Cat6']],
  },
  {
    title: 'Para montar e instalar',
    skip: 'Um pendrive emprestado resolve: você só usa no dia.',
    checks: [
      'Uma chave Phillips média monta quase o PC inteiro.',
      'Um pendrive de 8 GB ou mais serve para instalar o Windows ou o Linux. Tudo o que estiver nele é apagado.',
      'O cooler que vem com o processador já costuma trazer pasta térmica. Se o seu for avulso, confira se ela acompanha.',
      'Um filtro de linha com proteção contra surto ajuda a proteger o PC e o monitor. Ele não substitui o aterramento da tomada.',
    ],
    searches: [['Pendrive', 'Pendrive 32GB USB 3.0'], ['Filtro de linha', 'Filtro de linha com protetor de surto DPS']],
  },
]

const buttons = (searches: Accessory['searches']) => searches.map(([label, query]) => `
      <p class="search"><span>${escapeHtml(label)}</span> ${searchStores().map((store) => `<a class="cta" href="${escapeHtml(store.href(query))}" target="_blank" rel="sponsored noopener"><span class="sr-only">Procurar ${escapeHtml(label)} na </span>${store.name}<span class="sr-only"> (abre em nova aba)</span></a>`).join(' ')}</p>`).join('')

const DESCRIPTION = 'Monitor, teclado, mouse, fone e Wi-Fi: o que falta para usar o PC que você montou, o que olhar em cada um e o que pode esperar.'

export const accessoriesPage: SearchPage = {
  slug: ACCESSORIES_PAGE.slice(1),
  group: 'Qual comprar',
  label: 'O que falta além das peças',
  title: 'O que comprar além das peças do PC',
  heading: 'O que comprar além das peças do PC',
  description: DESCRIPTION,
  updatedAt: '2026-12-24T00:00:00Z',
  parts: [],
  body: () => `
      <p>As peças somam o preço do gabinete para dentro. Para usar o PC no primeiro dia, você precisa de uma tela, um teclado e um mouse. O resto pode esperar.</p>
      <p>Antes de comprar, veja o que já tem em casa: em cada item dizemos quando dá para não gastar.</p>${ACCESSORY_LIST.map((item) => `
      <h2>${item.title}</h2>
      <p><strong>Dá para esperar?</strong> ${item.skip}</p>
      <ul>${item.checks.map((check) => `
        <li>${check}</li>`).join('')}
      </ul>${buttons(item.searches)}`).join('')}
      <h2>Sobre estes links</h2>
      <p>${escapeHtml(searchNote(searchStores()))} Não testamos modelos, então não indicamos marca: use a lista acima para comparar.</p>
      <p><a class="cta" href="/montar/orcamento">Ainda não escolheu as peças? Monte pelo seu valor</a></p>`,
}

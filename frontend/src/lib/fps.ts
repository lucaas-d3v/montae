/**
 * FPS medido por quem testou, com a página. Só entra número publicado, arredondado para o inteiro; nada é estimado nem
 * convertido de uma placa para outra. Sem teste assim, a placa fica fora e a página diz isso.
 */
export interface FpsSource {
  name: string
  url: string
  /** Quando o teste foi publicado. */
  published: string
  /** O que muda entre o teste e o PC da pessoa. */
  caveat: string
}

export interface FpsResult {
  game: string
  /** Qualidade usada no teste, em minúsculas. */
  settings: string
  fps: number
  url: string
}

export interface FpsTest {
  /** Nome curto da placa testada. */
  card: string
  /** As placas do catálogo com esse chip. */
  ids: readonly string[]
  source: FpsSource
  results: readonly FpsResult[]
  note?: string
  /** Das placas em `ids`, as que têm um chip mais fraco que o testado. */
  weaker?: readonly string[]
}

const COMPUTERBASE = 'https://www.computerbase.de/artikel/grafikkarten/rtx-5060-rtx-4060-rtx-3060-rx-7600-b580-rx-9060-xt-test.97078'

const MODERN: FpsSource = {
  name: 'ComputerBase',
  url: `${COMPUTERBASE}/seite-3`,
  published: '2026-05-18',
  caveat: 'As páginas de resultado não dizem o processador do teste. Com um processador mais simples, os números podem ser menores.',
}

const RX_580: FpsSource = {
  name: 'iChip, com os números do canal RandomGaminginHD',
  url: 'https://ichip.ru/novosti/vse-eshche-horosha-8-letnyuyu-videokartu-radeon-rx-580-protestirovali-v-2025-godu-903342',
  published: '2025-02-11',
  caveat: 'A página não diz o processador nem a versão da placa.',
}

/** DLSS ou FSR no modo Qualidade: o jogo desenha em resolução menor e aumenta a imagem. */
const UPSCALED = 'DLSS ou FSR em Qualidade'

const modern = (arcRaiders: number, battlefield6: number, blackOps7: number, shadows: number): FpsResult[] => [
  { game: 'ARC Raiders', settings: UPSCALED, fps: arcRaiders, url: `${COMPUTERBASE}/seite-3` },
  { game: 'Battlefield 6', settings: UPSCALED, fps: battlefield6, url: `${COMPUTERBASE}/seite-4` },
  { game: 'Call of Duty: Black Ops 7', settings: UPSCALED, fps: blackOps7, url: `${COMPUTERBASE}/seite-4` },
  { game: "Assassin's Creed Shadows", settings: UPSCALED, fps: shadows, url: `${COMPUTERBASE}/seite-3` },
]

/** Da mais fraca para a mais forte. */
export const FPS_TESTS: readonly FpsTest[] = [
  {
    card: 'RX 580',
    ids: ['gpu-husky-alpha-rx580-8gb', 'gpu-vinik-rx580-8gb', 'gpu-kinology-rx580-2048sp-8gb'],
    source: RX_580,
    weaker: ['gpu-vinik-rx580-8gb', 'gpu-kinology-rx580-2048sp-8gb'],
    note: 'As RX 580 da Vinik e da Kinology têm 2048 unidades de processamento, menos que a RX 580 original. Espere um pouco menos nelas.',
    results: [
      { game: 'Counter-Strike 2', settings: 'mínima', fps: 191, url: RX_580.url },
      { game: 'Fortnite', settings: 'baixa', fps: 131, url: RX_580.url },
      { game: 'Red Dead Redemption 2', settings: 'média', fps: 67, url: RX_580.url },
      { game: 'Cyberpunk 2077', settings: 'alta, com FSR', fps: 65, url: RX_580.url },
      { game: 'Starfield', settings: 'mínima', fps: 36, url: RX_580.url },
    ],
  },
  { card: 'RTX 3060 12 GB', ids: ['gpu-husky-alpha-rtx3060-12gb', 'gpu-inno3d-rtx3060-twin-x2-12gb'], source: MODERN, results: modern(87, 55, 77, 43) },
  { card: 'RX 7600', ids: ['gpu-pcyes-rx7600-8gb-edge'], source: MODERN, note: 'O ComputerBase avisa que a imagem fica pior nela, porque usa o FSR 3.1.', results: modern(98, 65, 120, 56) },
  { card: 'RTX 4060', ids: ['gpu-pcyes-rtx4060-8gb'], source: MODERN, results: modern(111, 68, 107, 56) },
  { card: 'RTX 5060', ids: ['gpu-msi-rtx5060-ventus-2x-oc', 'gpu-inno3d-rtx5060-twin-x2'], source: MODERN, results: modern(134, 87, 126, 66) },
]

export const FPS_PAGE = '/fps-por-placa-de-video'

export function fpsFor(gpuId: string | null | undefined): FpsTest | null {
  return FPS_TESTS.find((test) => gpuId !== null && gpuId !== undefined && test.ids.includes(gpuId)) ?? null
}

const LIST = new Intl.ListFormat('pt-BR', { type: 'conjunction' })

/** Três jogos em uma frase: "Em Full HD, a RX 580 fez 191 FPS em Counter-Strike 2 (qualidade mínima)…". */
export function fpsText(test: FpsTest, gpuId?: string): string {
  const same = test.results.every((result) => result.settings === test.results[0]?.settings)
  const games = test.results.slice(0, 3).map((result) => `${result.fps} FPS em ${result.game}${same ? '' : ` (qualidade ${result.settings})`}`)
  return `Em Full HD, testes publicados mediram na ${test.card} ${LIST.format(games)}${same ? `, com ${test.results[0]?.settings}` : ''}.${gpuId !== undefined && test.weaker?.includes(gpuId) ? ' A deste PC é uma versão um pouco mais fraca.' : ''}`
}

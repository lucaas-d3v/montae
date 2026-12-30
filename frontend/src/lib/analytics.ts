/**
 * Contagem de visitas e de saídas para as lojas, sem cookie nem dado pessoal.
 *
 * Como uma tela mede a saída (a folha da montagem, por exemplo):
 *
 *   import { exitAttributes } from '../../lib/analytics'
 *   <li {...exitAttributes({ tela: 'folha', categoria: pick.component_type, posicao: index + 1 })}>
 *     <a href={store.href(query, 'folha')}>Buscar na Amazon</a>
 *     <a href={offerUrl} {...exitAttributes({ tela: 'folha', loja: offer.store })}>visto na KaBuM!</a>
 *   </li>
 *
 * - `exitAttributes` devolve atributos `data-*`; eles podem ir no próprio link ou em qualquer elemento acima dele,
 *   e o mais próximo do link vale.
 * - `store.href(busca, tela)` (de `storeSearch.ts`) põe a tela no `sub_id` da Shopee.
 * - O `RootLayout` liga `listenStoreExits()` uma vez: clique comum e clique do meio (abrir em nova aba) contam.
 *
 * O evento sai como `procurar-na-loja/amazon/folha/gpu/3` ou `ir-para-loja/kabum/folha/cpu/1`
 * (tipo de saída, loja, tela, categoria, posição); o que faltar vira `-`, e o fim vazio é cortado.
 * Só entram valores de listas fixas: tela de `SCREENS`, categoria de `COMPONENT_TYPES`, posição de 1 a 99 e a loja
 * de uma lista curta (a da busca vem do endereço do link; a do `/r/` vem de `loja`, e loja fora da lista vira `outra`).
 * Nunca o valor, o nome da peça nem qualquer dado da pessoa. Um atributo fora dessas listas é descartado, não enviado.
 */
import { COMPONENT_TYPES, type ComponentType } from '../api/dto'
import { goatcounterUrl, hitUrl, type Hit } from './goatcounter'
import { isScreen, searchStoreOf, type Screen } from './storeSearch'

const BASE = goatcounterUrl(import.meta.env.VITE_GOATCOUNTER)

export const COUNTS_VISITS = BASE !== null

function optedOut(): boolean {
  return navigator.doNotTrack === '1' || (navigator as { globalPrivacyControl?: boolean }).globalPrivacyControl === true
}

/** Uma imagem de 1 px: sem script de terceiros, cookie nem armazenamento, e sem mandar o endereço da página. */
function send(hit: Hit): void {
  if (BASE === null || optedOut()) return
  const image = new Image()
  image.referrerPolicy = 'no-referrer'
  image.src = hitUrl(BASE, hit)
}

let firstView = true

export function countView(path: string, search: string): void {
  // O site de origem e a campanha só valem para a chegada: depois, a pessoa já está no Montaê.
  send(firstView ? { path, search, referrer: document.referrer, origin: window.location.origin } : { path })
  firstView = false
}

export type CountedEvent = 'montagem' | 'montagem-sem-resultado' | 'ir-para-loja' | 'procurar-na-loja'

export function countEvent(path: CountedEvent, detail: readonly string[] = []): void {
  send({ path: [path, ...detail].join('/'), event: true })
}

/** Faixas de valor em reais. O valor digitado nunca sai: só em qual faixa ele cai. */
const BANDS = [1_000, 1_500, 2_000, 3_000, 4_000, 6_000, 8_000] as const

/** `['ate-1500', 'economico', 'jogos']`: mostra em que faixa e modo falta PC bom, sem dizer quanto a pessoa tem. */
export function mountDetail(budgetCents: number, { safe, work }: { safe: boolean; work: boolean }): string[] {
  const band = BANDS.find((limit) => budgetCents <= limit * 100)
  return [band ? `ate-${band}` : 'acima-de-8000', safe ? 'seguro' : 'economico', work ? 'trabalho' : 'jogos']
}

/** De onde saiu o clique para a loja. */
export interface ExitPlace {
  tela: Screen
  categoria?: ComponentType
  /** Posição da peça na lista, a partir de 1. */
  posicao?: number
  /** Loja do link `/r/` ("KaBuM!"); a dos botões de busca sai do endereço. */
  loja?: string
}

export interface ExitAttributes {
  'data-tela': Screen
  'data-categoria'?: ComponentType
  'data-posicao'?: string
  'data-loja'?: string
}

/** Atributos para espalhar no link de saída ou num elemento acima dele. */
export function exitAttributes({ tela, categoria, posicao, loja }: ExitPlace): ExitAttributes {
  return {
    'data-tela': tela,
    ...(categoria === undefined ? {} : { 'data-categoria': categoria }),
    ...(posicao === undefined ? {} : { 'data-posicao': String(posicao) }),
    ...(loja === undefined ? {} : { 'data-loja': loja }),
  }
}

const MAX_POSITION = 99

/** Lojas do catálogo (e as prováveis próximas). Qualquer outra vira "outra": o nome nunca sai como texto livre. */
const OFFER_STORES = ['kabum', 'terabyte', 'pichau', 'mercadolivre', 'magalu', 'amazon', 'shopee', 'aliexpress'] as const

/** "KaBuM!" vira "kabum". */
function storeSlug(name: string | null): string | null {
  if (name === null) return null
  const slug = name.normalize('NFD').replace(/[^A-Za-z0-9]/g, '').toLowerCase()
  return (OFFER_STORES as readonly string[]).includes(slug) ? slug : 'outra'
}

function nearest(link: Element, name: string): string | null {
  return link.closest(`[data-${name}]`)?.getAttribute(`data-${name}`) ?? null
}

function position(value: string | null): string | null {
  if (value === null || !/^\d{1,2}$/.test(value)) return null
  const number = Number(value)
  return number >= 1 && number <= MAX_POSITION ? String(number) : null
}

/** O caminho do evento para um link de saída, ou `null` se o link não leva a uma loja. */
export function exitEvent(link: HTMLAnchorElement): string | null {
  if (!URL.canParse(link.href)) return null
  const url = new URL(link.href)
  const search = searchStoreOf(url)
  const redirect = url.pathname.startsWith('/r/')
  if (!redirect && search === null) return null
  const screen = nearest(link, 'tela')
  const category = nearest(link, 'categoria')
  const parts = [
    redirect ? 'ir-para-loja' : 'procurar-na-loja',
    redirect ? storeSlug(nearest(link, 'loja')) : search,
    isScreen(screen) ? screen : null,
    category !== null && (COMPONENT_TYPES as readonly string[]).includes(category) ? category : null,
    position(nearest(link, 'posicao')),
  ]
  while (parts.at(-1) === null) parts.pop()
  return parts.map((part) => part ?? '-').join('/')
}

/** Conta a saída para a loja em qualquer tela, sem espalhar a chamada por cada botão. */
export function countStoreClicks(event: MouseEvent): void {
  // Do `auxclick`, só o botão do meio abre o link; o direito abre o menu.
  if (event.type === 'auxclick' && event.button !== 1) return
  const link = event.target instanceof Element ? event.target.closest('a[href]') : null
  if (!(link instanceof HTMLAnchorElement)) return
  const path = exitEvent(link)
  if (path !== null) send({ path, event: true })
}

/** Liga a contagem de saídas no documento; devolve a função que desliga. */
export function listenStoreExits(target: Document = document): () => void {
  target.addEventListener('click', countStoreClicks)
  target.addEventListener('auxclick', countStoreClicks)
  return () => {
    target.removeEventListener('click', countStoreClicks)
    target.removeEventListener('auxclick', countStoreClicks)
  }
}

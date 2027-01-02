import type { ComponentType } from '../api/dto.ts'

/**
 * Busca da peça em lojas com programa de afiliados, sem preço nem anúncio escolhido.
 * Os códigos são públicos: aparecem em todo link. Vazio desliga a loja.
 * O Mercado Livre fica de fora: link de busca não rende comissão, e o programa não deixa montar o link à mão.
 *
 * De qual tela veio o clique: `store.href(busca, 'folha')`. Na Shopee isso vira `sub_id=montae-folha`, e o relatório
 * de afiliados separa as vendas por tela (o hífen divide os sub_ids; confira no painel que chegam como Sub_id1 e Sub_id2).
 * Sem tela, o link fica como sempre foi, com `sub_id=montae`. A Amazon ainda usa uma tag só: um tracking ID por tela
 * depende de o dono criá-los no painel de associados.
 */
export const AMAZON_TAG = 'montae04-20'
export const SHOPEE_AFFILIATE_ID = '18315201435'

/** Vire `true` quando a Awin aprovar o AliExpress: antes disso o link abre, mas não rende comissão. */
export const ALIEXPRESS_APPROVED = false
const AWIN_PUBLISHER = '3196224'
const AWIN_ALIEXPRESS = '125862'

/** As telas que levam a uma loja. Lista fixa: o nome vai no link e na contagem, então nunca é texto livre. */
export const SCREENS = ['folha', 'peca', 'lista', 'catalogo', 'acessorios', 'guia'] as const
export type Screen = (typeof SCREENS)[number]

export const isScreen = (value: unknown): value is Screen => typeof value === 'string' && (SCREENS as readonly string[]).includes(value)

/** `montae` ou `montae-folha`: só letras minúsculas, número e hífen, do jeito que a Shopee aceita. */
export function shopeeSubId(screen?: Screen): string {
  return screen !== undefined && isScreen(screen) ? `montae-${screen}` : 'montae'
}

export interface SearchStore {
  name: 'Amazon' | 'Shopee' | 'AliExpress'
  href: (query: string, screen?: Screen) => string
}

export function searchStores(amazonTag: string = AMAZON_TAG, shopeeId: string = SHOPEE_AFFILIATE_ID, aliexpress: boolean = ALIEXPRESS_APPROVED): SearchStore[] {
  if (amazonTag !== '' && !/^[a-z0-9][a-z0-9-]*-2\d$/.test(amazonTag)) throw new Error(`Código de associado da Amazon inválido, esperado algo como montae-20: ${amazonTag}`)
  if (shopeeId !== '' && !/^\d{6,20}$/.test(shopeeId)) throw new Error(`ID de afiliado da Shopee inválido, esperado só números: ${shopeeId}`)
  return [
    ...(amazonTag === '' ? [] : [{ name: 'Amazon' as const, href: (query: string) => `https://www.amazon.com.br/s?${new URLSearchParams({ k: query, tag: amazonTag })}` }]),
    // Formato do guia da Shopee: a página de destino vai codificada em `origin_link`.
    ...(shopeeId === ''
      ? []
      : [{ name: 'Shopee' as const, href: (query: string, screen?: Screen) => `https://s.shopee.com.br/an_redir?${new URLSearchParams({ origin_link: `https://shopee.com.br/search?${new URLSearchParams({ keyword: query })}`, affiliate_id: shopeeId, sub_id: shopeeSubId(screen) })}` }]),
    ...(aliexpress
      ? [{ name: 'AliExpress' as const, href: (query: string) => `https://www.awin1.com/cread.php?${new URLSearchParams({ awinmid: AWIN_ALIEXPRESS, awinaffid: AWIN_PUBLISHER, ued: `https://pt.aliexpress.com/w/wholesale.html?${new URLSearchParams({ SearchText: query })}` })}` }]
      : []),
  ]
}

const SEARCH_PREFIX: Record<ComponentType, string> = {
  cpu: 'Processador',
  motherboard: 'Placa-mãe',
  ram: 'Memória',
  storage: '',
  gpu: 'Placa de vídeo',
  cooler: 'Cooler',
  case: 'Gabinete',
  psu: 'Fonte',
  other: '',
}

export function queryFor(type: ComponentType, shortName: string): string {
  const prefix = SEARCH_PREFIX[type]
  return prefix && !shortName.startsWith(prefix) ? `${prefix} ${shortName}` : shortName
}

/** Peça sem marca só existe dentro de um kit: buscar "Cooler do kit" não acha nada. */
export function searchQuery({ component_type, short_name, brand }: { component_type: ComponentType; short_name: string; brand: string | null }): string | null {
  return brand ? queryFor(component_type, short_name) : null
}

/** "Amazon e Shopee", "Amazon, Shopee ou AliExpress". */
export function storeNames(stores: readonly SearchStore[], type: 'conjunction' | 'disjunction' = 'conjunction'): string {
  return new Intl.ListFormat('pt-BR', { type }).format(stores.map(({ name }) => name))
}

/** Compra de fora paga imposto e demora: dizer antes do clique, não depois. */
function importNote(stores: readonly SearchStore[]): string {
  if (stores.some(({ name }) => name === 'AliExpress')) return ' No AliExpress, muita peça vem de fora do país: some o imposto e o prazo.'
  return stores.some(({ name }) => name === 'Shopee') ? ' Na Shopee, olhe se o envio é do exterior: aí entram imposto e prazo maior.' : ''
}

/** Fica junto dos botões: o preço ao lado deles é de outra loja. */
export function buttonsNote(stores: readonly SearchStore[]): string {
  return `“Comprar”, ou o botão com preço, abre o anúncio que conferimos. “Buscar” abre a busca da peça na ${storeNames(stores, 'disjunction')}. São links de afiliado. O preço da lista é o da loja escrita embaixo dele.${importNote(stores)}`
}

/** O que falta para usar o PC e a lista não soma. */
export const ACCESSORIES: readonly SearchItem[] = [
  { label: 'Monitor', query: 'Monitor Full HD' },
  { label: 'Teclado e mouse', query: 'Kit teclado e mouse USB' },
  { label: 'Fone', query: 'Headset com microfone' },
  { label: 'Adaptador Wi-Fi', query: 'Adaptador Wi-Fi USB' },
]

export interface SearchItem {
  label: string
  query: string
}

export function searchNote(stores: readonly SearchStore[]): string {
  const amazon = stores.some(({ name }) => name === 'Amazon') ? ' Como associado da Amazon, o Montaê recebe por compras qualificadas.' : ''
  return `São links de afiliado: uns abrem o anúncio que conferimos, outros a busca da loja. Confira se é o mesmo modelo, o vendedor e o preço com frete.${importNote(stores)}${amazon}`
}

/** Host do link de busca e a loja que ele abre, como vai na contagem. */
const SEARCH_HOSTS: Readonly<Record<string, string>> = { 'www.amazon.com.br': 'amazon', 's.shopee.com.br': 'shopee', 'www.awin1.com': 'aliexpress' }

export const isSearchLink = (url: URL): boolean => Object.hasOwn(SEARCH_HOSTS, url.hostname)

/** "amazon", "shopee" ou "aliexpress"; `null` se o link não é de busca. */
export const searchStoreOf = (url: URL): string | null => SEARCH_HOSTS[url.hostname] ?? null

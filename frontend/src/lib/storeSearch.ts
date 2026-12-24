import type { ComponentType } from '../api/dto.ts'

/**
 * Busca da peça em lojas com programa de afiliados, sem preço nem anúncio escolhido.
 * Os códigos são públicos: aparecem em todo link. Vazio desliga a loja.
 * O Mercado Livre fica de fora: link de busca não rende comissão, e o programa não deixa montar o link à mão.
 */
export const AMAZON_TAG = 'montae04-20'
export const SHOPEE_AFFILIATE_ID = '18315201435'

export interface SearchStore {
  name: 'Amazon' | 'Shopee'
  href: (query: string) => string
}

export function searchStores(amazonTag: string = AMAZON_TAG, shopeeId: string = SHOPEE_AFFILIATE_ID): SearchStore[] {
  if (amazonTag !== '' && !/^[a-z0-9][a-z0-9-]*-2\d$/.test(amazonTag)) throw new Error(`Código de associado da Amazon inválido, esperado algo como montae-20: ${amazonTag}`)
  if (shopeeId !== '' && !/^\d{6,20}$/.test(shopeeId)) throw new Error(`ID de afiliado da Shopee inválido, esperado só números: ${shopeeId}`)
  return [
    ...(amazonTag === '' ? [] : [{ name: 'Amazon' as const, href: (query: string) => `https://www.amazon.com.br/s?${new URLSearchParams({ k: query, tag: amazonTag })}` }]),
    // Formato do guia da Shopee: a página de destino vai codificada em `origin_link`.
    ...(shopeeId === ''
      ? []
      : [{ name: 'Shopee' as const, href: (query: string) => `https://s.shopee.com.br/an_redir?${new URLSearchParams({ origin_link: `https://shopee.com.br/search?${new URLSearchParams({ keyword: query })}`, affiliate_id: shopeeId, sub_id: 'montae' })}` }]),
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

/** Fica junto dos botões: o preço ao lado deles é de outra loja. */
export function buttonsNote(stores: readonly SearchStore[]): string {
  return `Os botões abrem a busca da peça na ${stores.map(({ name }) => name).join(' ou na ')}, com link de afiliado. O preço da lista é o da loja escrita embaixo dele.`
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
  return `São links de afiliado que abrem a busca da loja. Confira se é o mesmo modelo, o vendedor e o preço com frete.${amazon}`
}

export const isSearchLink = (url: URL): boolean => url.hostname === 'www.amazon.com.br' || url.hostname === 's.shopee.com.br'

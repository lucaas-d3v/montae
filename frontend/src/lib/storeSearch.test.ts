import { describe, expect, it } from 'vitest'
import { AMAZON_TAG, SHOPEE_AFFILIATE_ID, buttonsNote, isSearchLink, searchNote, searchQuery, searchStores } from './storeSearch'

describe('busca em lojas afiliadas', () => {
  it('sem código, a loja não aparece', () => {
    expect(searchStores('', '')).toEqual([])
    expect(searchStores('montae-20', '').map(({ name }) => name)).toEqual(['Amazon'])
    expect(searchStores('', '18300000000').map(({ name }) => name)).toEqual(['Shopee'])
  })

  it('os códigos do site são válidos', () => {
    expect(() => searchStores(AMAZON_TAG, SHOPEE_AFFILIATE_ID)).not.toThrow()
  })

  it('código errado falha em vez de perder a comissão calado', () => {
    for (const tag of ['montae', 'Montae-20', 'montae-20&x=1', 'https://amzn.to/x']) expect(() => searchStores(tag, '')).toThrow(/Amazon/)
    for (const id of ['an_183', '12', '18300000000 ']) expect(() => searchStores('', id)).toThrow(/Shopee/)
  })

  it('leva o código e o nome da peça, codificados', () => {
    const [amazon, shopee] = searchStores('montae-20', '18300000000').map(({ href }) => new URL(href('Fonte S3+ & cia 500 W')))
    expect(amazon?.origin).toBe('https://www.amazon.com.br')
    expect(amazon?.searchParams.get('tag')).toBe('montae-20')
    expect(amazon?.searchParams.get('k')).toBe('Fonte S3+ & cia 500 W')
    expect(shopee?.origin + (shopee?.pathname ?? '')).toBe('https://s.shopee.com.br/an_redir')
    expect(shopee?.searchParams.get('affiliate_id')).toBe('18300000000')
    const target = new URL(shopee?.searchParams.get('origin_link') ?? '')
    expect(target.origin + target.pathname).toBe('https://shopee.com.br/search')
    expect(target.searchParams.get('keyword')).toBe('Fonte S3+ & cia 500 W')
    expect([amazon!, shopee!, new URL('https://www.kabum.com.br/produto/1')].map(isSearchLink)).toEqual([true, true, false])
  })

  it('o AliExpress entra pela Awin quando for aprovado, com o aviso de imposto', () => {
    expect(searchStores('montae-20', '', false).map(({ name }) => name)).toEqual(['Amazon'])
    const stores = searchStores('montae-20', '18300000000', true)
    const link = new URL(stores[2]!.href('Memória 8 GB & cia'))
    expect(link.origin + link.pathname).toBe('https://www.awin1.com/cread.php')
    expect([link.searchParams.get('awinmid'), link.searchParams.get('awinaffid')]).toEqual(['125862', '3196224'])
    const target = new URL(link.searchParams.get('ued') ?? '')
    expect([target.hostname, target.searchParams.get('SearchText')]).toEqual(['pt.aliexpress.com', 'Memória 8 GB & cia'])
    expect(isSearchLink(link)).toBe(true)
    expect(buttonsNote(stores)).toContain('Amazon, Shopee ou AliExpress')
    for (const note of [buttonsNote, searchNote]) {
      expect(note(stores)).toContain('imposto')
      expect(note(searchStores('montae-20', '', false))).not.toContain('imposto')
    }
  })

  it('a busca diz o tipo da peça, sem repetir, e pula a peça que só existe no kit', () => {
    expect(searchQuery({ component_type: 'cpu', short_name: 'Ryzen 5 5500', brand: 'AMD' })).toBe('Processador Ryzen 5 5500')
    expect(searchQuery({ component_type: 'storage', short_name: 'SSD Hawking 480 GB', brand: 'Hawking' })).toBe('SSD Hawking 480 GB')
    expect(searchQuery({ component_type: 'cooler', short_name: 'Cooler Master Hyper 212', brand: 'Cooler Master' })).toBe('Cooler Master Hyper 212')
    expect(searchQuery({ component_type: 'cooler', short_name: 'Cooler do kit', brand: null })).toBeNull()
  })
})

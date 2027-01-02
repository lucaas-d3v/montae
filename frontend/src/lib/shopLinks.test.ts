import { describe, expect, it } from 'vitest'
import type { PriceOut } from '../api/dto'
import { paidOffer, shopLinks } from './shopLinks'

const offer = (given: Partial<PriceOut>): PriceOut => ({
  id: 'x-shopee', component_id: 'x', store: 'Shopee', price_cents: 10_000, pix_price_cents: null, import_tax_cents: null, currency: 'BRL',
  last_updated_iso8601: '2027-01-02T00:00:00Z', freshness: 'fresh', source: 'API', url: 'https://shopee.com.br/product/1/2', in_stock: true,
  note: null, origin: 'api', sold_by: 'partner', seller: 'Loja', ...given,
})
const shopee = (prices: PriceOut[], listed: number | null) => shopLinks('Peça', prices, listed).find(({ store }) => store === 'Shopee')

describe('botões de loja', () => {
  it('vão direto ao anúncio conferido e dizem o preço quando ele é outro', () => {
    expect(shopee([offer({})], 10_000)).toMatchObject({ href: expect.stringMatching(/\/r\/x-shopee$/), label: 'Comprar na Shopee' })
    expect(shopee([offer({})], 9_000)?.label.replace(/\s/g, ' ')).toBe('Shopee: R$ 100,00')
  })

  it('abrem a busca quando não há anúncio que dê para comprar', () => {
    for (const prices of [[], [offer({ in_stock: false })], [offer({ freshness: 'stale' })], [offer({ store: 'KaBuM!' })]]) {
      expect(paidOffer(prices, 'Shopee')).toBeNull()
      expect(shopee(prices, 10_000)).toMatchObject({ href: expect.stringContaining('s.shopee.com.br'), label: 'Buscar na Shopee' })
    }
  })
})

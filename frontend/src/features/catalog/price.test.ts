import { describe, expect, it } from 'vitest'
import catalogFixture from '../../test/fixtures/catalog.json'
import { parseCatalogResponse } from '../../api/guards'
import { makeComponent } from '../../test/factories'
import { agingNotice, comparablePriceCents, componentPrice, formatMoney, priceStateOf, priceStateText, summarizePrices } from './price'

const OBSERVED = '2026-10-25T16:47:22Z'
const catalog = parseCatalogResponse(catalogFixture)

describe('estado do preço', () => {
  it('vem do frescor calculado pela API', () => {
    expect(priceStateOf(null)).toBe('none')
    expect(priceStateOf({ freshness: 'fresh', inStock: true })).toBe('fresh')
    expect(priceStateOf({ freshness: 'aging', inStock: null })).toBe('aging')
    expect(priceStateOf({ freshness: 'stale', inStock: true })).toBe('stale')
    expect(priceStateOf({ freshness: 'fresh', inStock: false })).toBe('unavailable')
  })

  it('data não avaliável pela API não vira preço recente', () => {
    expect(priceStateOf({ freshness: null, inStock: true })).toBe('registered')
  })

  it('o aviso de preço aging traz a data no horário de Brasília', () => {
    expect(agingNotice(OBSERVED)).toBe('Preço visto em 25/10/2026 — confira na loja')
    expect(agingNotice('2026-10-26T02:00:00Z')).toBe('Preço visto em 25/10/2026 — confira na loja')
    expect(priceStateText('aging', OBSERVED)).toBe('Preço visto em 25/10/2026 — confira na loja')
    expect(priceStateText('stale', OBSERVED)).toBe('Preço desatualizado')
  })
})

describe('preço do componente', () => {
  it('não inventa preço', () => {
    expect(componentPrice(makeComponent())).toBeNull()
    expect(comparablePriceCents(makeComponent())).toBeNull()
  })

  it('só BRL é comparável', () => {
    expect(comparablePriceCents(makeComponent({ price_cents: 10, price_currency: 'BRL' }))).toBe(10)
    expect(comparablePriceCents(makeComponent({ price_cents: 10, price_currency: 'USD' }))).toBeNull()
  })

  it('outras moedas mantêm o código, sem conversão', () => {
    expect(formatMoney(12_345, 'BRL')).toBe('R$ 123,45')
    expect(formatMoney(12_345, 'USD')).toBe('USD 123,45')
  })
})

describe('resumo do catálogo', () => {
  it('conta com os dados reais e nunca com valores fixos', () => {
    const summary = summarizePrices(catalog, new Date('2026-10-31T12:00:00Z'))
    const priced = catalog.components.filter((component) => component.price_cents !== null)
    expect(summary.total).toBe(catalog.catalog.component_count)
    expect(summary.withPrice).toBe(priced.length)
    expect(summary.stale).toBe(priced.filter((component) => component.price_freshness === 'stale').length)
    expect(summary.aging).toBe(priced.filter((component) => component.price_freshness === 'aging').length)
    expect(summary.newestIso).toBeTruthy()
  })

  it('conta aging e stale pelo campo da API', () => {
    const tagged = {
      ...catalog,
      components: catalog.components.map((component, index) => (component.price_cents === null ? component : { ...component, price_freshness: index % 2 === 0 ? ('stale' as const) : ('aging' as const) })),
    }
    const summary = summarizePrices(tagged)
    expect(summary.stale + summary.aging).toBe(summary.withPrice)
  })
})

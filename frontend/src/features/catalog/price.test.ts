import { describe, expect, it } from 'vitest'
import catalogFixture from '../../test/fixtures/catalog.json'
import { parseCatalogResponse } from '../../api/guards'
import { makeComponent } from '../../test/factories'
import { comparablePriceCents, componentPrice, formatMoney, isPriceStale, priceStateOf, summarizePrices } from './price'

const OBSERVED = '2026-10-25T16:47:22Z'
const catalog = parseCatalogResponse(catalogFixture)

describe('estado do preço', () => {
  it('usa a janela informada, com a mesma comparação do backend', () => {
    expect(isPriceStale(OBSERVED, 30, new Date('2026-11-24T16:47:22Z'))).toBe(false)
    expect(isPriceStale(OBSERVED, 30, new Date('2026-11-24T16:47:23Z'))).toBe(true)
    expect(isPriceStale(OBSERVED, 7, new Date('2026-11-24T16:47:22Z'))).toBe(true)
  })

  it('data não interpretável não é vencida', () => {
    expect(isPriceStale('ontem', 30)).toBe(false)
    expect(isPriceStale(null, 30)).toBe(false)
  })

  it('diferencia registrado, desatualizado, indisponível e sem preço', () => {
    const now = new Date('2026-10-31T12:00:00Z')
    expect(priceStateOf(null, 30, now)).toBe('none')
    expect(priceStateOf({ observedIso: OBSERVED, inStock: true }, 30, now)).toBe('registered')
    expect(priceStateOf({ observedIso: OBSERVED, inStock: null }, 30, now)).toBe('registered')
    expect(priceStateOf({ observedIso: OBSERVED, inStock: true }, 1, now)).toBe('stale')
    expect(priceStateOf({ observedIso: OBSERVED, inStock: false }, 30, now)).toBe('unavailable')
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
    const fresh = summarizePrices(catalog, new Date('2026-10-31T12:00:00Z'))
    expect(fresh.total).toBe(catalog.catalog.component_count)
    expect(fresh.withPrice).toBe(catalog.components.filter((component) => component.price_cents !== null).length)
    expect(fresh.stale).toBe(0)
    expect(fresh.newestIso).toBeTruthy()
  })

  it('detecta preços vencidos conforme a data', () => {
    const later = summarizePrices(catalog, new Date('2027-06-01T00:00:00Z'))
    expect(later.stale).toBe(later.withPrice)
  })
})

import { describe, expect, it } from 'vitest'
import catalogFixture from '../../test/fixtures/catalog.json'
import { parseCatalogResponse } from '../../api/guards'
import { makeComponent } from '../../test/factories'
import { comparablePriceCents, componentPrice, formatMoney, priceNotice, priceStateOf, summarizePrices } from './price'

const catalog = parseCatalogResponse(catalogFixture)

describe('estado do preço', () => {
  it('lê a validade diretamente da API e diferencia registrado, aging, desatualizado, indisponível e sem preço', () => {
    expect(priceStateOf(null)).toBe('none')
    expect(priceStateOf({ freshness: 'fresh', inStock: true })).toBe('registered')
    expect(priceStateOf({ freshness: 'fresh', inStock: null })).toBe('registered')
    expect(priceStateOf({ freshness: 'aging', inStock: true })).toBe('aging')
    expect(priceStateOf({ freshness: 'stale', inStock: true })).toBe('stale')
    expect(priceStateOf({ freshness: 'stale', inStock: false })).toBe('unavailable')
    expect(priceStateOf({ freshness: 'aging', inStock: false })).toBe('unavailable')
  })

  it('formata o aviso de preço aging no horário de Brasília', () => {
    expect(priceNotice('2026-12-21T01:00:00Z')).toBe('Preço visto em 20/12, confira na loja')
    expect(priceNotice(null)).toBeNull()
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
  // A validade de cada preço do catálogo real muda toda semana: aqui todos começam em dia.
  const current = {
    ...catalog,
    components: catalog.components.map((component) => (component.price_cents === null ? component : { ...component, price_freshness: 'current' as const })),
  }

  it('conta com os dados da API e nunca recalcula a janela no cliente', () => {
    const fresh = summarizePrices(current, new Date('2026-12-20T18:00:00Z'))
    expect(fresh.total).toBe(catalog.catalog.component_count)
    expect(fresh.withPrice).toBe(catalog.components.filter((component) => component.price_cents !== null).length)
    expect(fresh.aging).toBe(0)
    expect(fresh.stale).toBe(0)
    expect(fresh.newestIso).toBeTruthy()
  })

  it('conta preços aging e stale vindos da API', () => {
    const [first, second] = catalog.components.filter((component) => component.price_cents !== null)
    const mixed = {
      ...current,
      components: current.components.map((component) => {
        if (component.id === first?.id) return { ...component, price_freshness: 'aging' as const }
        if (component.id === second?.id) return { ...component, price_freshness: 'stale' as const }
        return component
      }),
    }
    const summary = summarizePrices(mixed)
    expect(summary.aging).toBe(1)
    expect(summary.stale).toBe(1)
  })
})

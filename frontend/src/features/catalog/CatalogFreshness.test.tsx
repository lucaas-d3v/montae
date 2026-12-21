import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { parseCatalogResponse } from '../../api/guards'
import catalogFixture from '../../test/fixtures/catalog.json'
import { CatalogFreshness } from './CatalogFreshness'

const data = parseCatalogResponse(catalogFixture)

describe('CatalogFreshness', () => {
  it('resume o catálogo com os números da API, sem alerta enquanto os preços valem', () => {
    render(<CatalogFreshness data={data} now={new Date('2026-12-21T12:00:00Z')} />)
    expect(screen.getByText('Componentes').nextElementSibling?.textContent).toBe(String(data.catalog.component_count))
    expect(screen.getByText(`${data.catalog.max_price_age_days} dias`)).toBeTruthy()
    expect(screen.getByText(/não cotações em tempo real/)).toBeTruthy()
    expect(screen.queryByText(/desatualizados/)).toBeNull()
  })

  it('identifica os preços de coleta manual e a verificação mais antiga (C-02)', () => {
    const priced = data.components.filter((component) => component.price_cents !== null)
    const manual = {
      ...data,
      components: data.components.map((component, index) =>
        component.price_cents !== null ? { ...component, price_origin: 'manual' as const, price_updated_at: index === data.components.indexOf(priced[0] as typeof component) ? '2026-10-25T17:52:00Z' : '2026-11-01T13:45:17Z' } : component,
      ),
    }
    render(<CatalogFreshness data={manual} now={new Date('2026-11-02T12:00:00Z')} />)
    expect(screen.getByText(/Todos os preços são de coleta manual/)).toBeTruthy()
    expect(screen.getByText('Verificação mais antiga').nextElementSibling?.textContent).toBe('25/10/2026')
  })

  it('não presume a origem quando a API não a informa', () => {
    const unknownOrigin = {
      ...data,
      components: data.components.map((component) => ({ ...component, price_origin: null })),
    }
    render(<CatalogFreshness data={unknownOrigin} now={new Date('2026-12-21T12:00:00Z')} />)
    expect(screen.getByText(/origem não informada/)).toBeTruthy()
  })

  it('explica quando há preços aging dentro da janela de 30 dias', () => {
    const aging = {
      ...data,
      components: data.components.map((component) => (component.price_cents !== null ? { ...component, price_freshness: 'aging' as const } : component)),
    }
    render(<CatalogFreshness data={aging} now={new Date('2027-01-01T00:00:00Z')} />)
    expect(screen.getByText(/com aviso para conferir na loja/)).toBeTruthy()
    expect(screen.queryByText(/desatualizados/)).toBeNull()
  })

  it('explica quando todos os preços venceram', () => {
    const stale = {
      ...data,
      components: data.components.map((component) => (component.price_cents !== null ? { ...component, price_freshness: 'stale' as const } : component)),
    }
    render(<CatalogFreshness data={stale} now={new Date('2027-06-01T00:00:00Z')} />)
    expect(screen.getByText('Todos os preços estão desatualizados')).toBeTruthy()
    expect(screen.getByText(/o motor não recomenda configurações com preço desatualizado/)).toBeTruthy()
  })

  it('distingue vencimento parcial', () => {
    const [first] = data.components.filter((component) => component.price_cents !== null)
    if (!first) throw new Error('fixture sem preço')
    const partial = {
      ...data,
      components: data.components.map((component) =>
        component.price_cents !== null ? { ...component, price_freshness: component.id === first.id ? ('stale' as const) : ('fresh' as const) } : component,
      ),
    }
    render(<CatalogFreshness data={partial} now={new Date('2027-06-01T00:00:00Z')} />)
    expect(screen.getByText('1 preço está desatualizado')).toBeTruthy()
  })
})
